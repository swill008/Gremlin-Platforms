# Stage 2 contract DRAFT: a gate that several paths pass, drawn once (Binding Flow Editor)

Writer GATES-CONTRACT (Claude Opus 5.5) for the lead, 2026-12-24, written 09:27-09:52 Central; round 2 by
GATES-CONTRACT-2 (Claude Opus 5.5), 10:01-10:14, from the check CHECK-GATES-CONTRACT (09:52-10:00), the lead's notes
and the central-box scan (`claude/audits/2026-12-24-central-box-more-places.md`). Read-only: no program code was
changed and nothing was committed. **Nothing here is approved to build.** It turns the user's five answers into rules,
owners, files, data shapes, tests and the spec text a later spec agent applies. Every real gap the answers and the spec
leave is a numbered question in section 12, each with a recommended a). Small details are the lead's calls, listed in
section 10, so the user can overturn each.

**After CHECK-GATES-CONTRACT-2 (the lead, 10:25):** its two should-fixes are applied: the height and places of a gate count from its first path number to its last, so a skipped path keeps its place (2.3); S109's red number is tagged [L 8], not the user's answer 4 (section 7; add L8 to the decision text's lead's calls when GATES-SPEC writes it). Its nits wait for the batch's docs pass (user's rule, 2026-12-24 10:15).

## Round 2 (2026-12-24, what changed)

The check's nine should-fixes, each closed:
1. **Two tests that pin today's drawing** are in 6.6 with owners: `test/qml/gremlin_style/tst_flow_lane_words.qml`
   (the Pause chip and "not run: paused" on the Mode gate) goes to GATES-QML (4.2); `hover.rs:156`'s
   `["gates"]["pause"] == false` is a merge-only line given in GATES-TEXT's report (4.3).
2. **The seams with the editing contract** (5.1, E-1 to E-13) are redone against EDIT as it stands in round 3:
   `chart.rs` and `status.rs` are merge-only for both groups (the lead's); EDIT's line building is in EDIT-RULES'
   `box_lines.rs`; `box_line`, `lone_box_line`, `settings_line` and `curve_words` stay until EDIT's merge step 3, and no
   line of this group touches them; both groups' lines in `size_json` and their order are given (E-1); EDIT-CORE also
   owns `core/health.rs` (E-12); the control boxes' heights of EDIT 3.11 (E-3). The 4.3 header and section 9 follow
   EDIT's merge steps 1, 3 and 4.
3. **The user's answers and the lead's calls are kept apart** in every spec tag of section 7: S70's device order (L1),
   S72's hover colour and path tooltip (L12) and S75's one Pause gate per device (L9) each have their own "lead's call"
   tag, as have the numbers, the top's count and tie (L2, L6, L7) and the Pause gate's words (L17).
4. **"central box" is the user's word** ("one central box", 09:15). It is not put in the glossary's "not" column; L17
   lists it as a draft term for the words list beside the lead's draft "a gate drawn once for several paths". The four
   questions say "the central box (D-6)", so each stands alone in the user's words.
5. **The count** is the number of paths that have the state shown on top; 2.5 says it plainly, and 6.2's test expects
   "4 paths" (4 inherited, 2 not active).
6. **The end-to-end test** (6.5) reads the state and the count separately (new objectName `flowCentralCount`, 3.4);
   Combat is a mode with no parent, made current with `modes.switch`, so Default's paths really don't run.
7. **Effort figures:** question 1 b)'s saving is a rough guess; question 4 a)'s lines are the lead's merge-only Rust
   lines, quoted from "Rust fixes without cargo: 1-4 min".
8. **Question 3 b)** is compared to picture D-3 without its bands (no line passes through, answer 1); "which you moved
   away from" is gone.
9. **The paused-places test** (6.3) sends places shifted by `COLUMN` and fails on today's code; it names risk 1.

The nits: "shared" is glossary row 152; the 3.3 example's height is 192 and point 3's y 246 (2.3's rule); S75's
**paused** and S72's "point" are marked draft; GATES-SPEC's effort is 3-12 min and section 8 gives an end-to-end total;
question 4 a) names its cost (a control box lit green in a lane whose mode isn't current); 2.3's overlap rule covers a
path's own gate in the same column; T2 is re-anchored to the trial tree's head `f14f81f0e` (read 10:05) and every line
cited in the files that changed since `6745ac055` (`FlowGate.qml`, `FlowLane.qml`, `FlowCanvas.qml`, `flow_cull.js`,
`flow_lights.js`, `flow_layout.rs`, `tests_paths.rs`, `tst_flow_lane_words.qml`) is re-read.

The lead's notes:
- **Six more page 16 statements** this change touches (the scan's "Related to the approved 09:26 change"): S71 (an
  Xbox-only path and the Claim gate drawn once, L5), S73 (its words become the words beside a point), S95 (the Mode
  gates follow the current mode), S99 (the layout order), S102 (the fold below 60%, question 2) and S121 (the hover
  picture of one binding keeps its own gates). Section 7 gives each its new text, "(was: …)" and its tag.
- **The four questions** (section 12) are rewritten to stand alone, in the standard format, with effort from
  timings.md naming the kind.
- Found while re-reading: a one-path lane's chip below 60% while paused (L22, 2.10, S102); a Pause gate's point for an
  Xbox-only path (2.3); the note band of LIVEFIX-4 stays for a path's own gates only (2.6); a mode switch changes words,
  never places (L19, S95).

**The user's words (the record, `claude/plans/2026-12-24-questions-0926-central-gate-box.md`):** asked for at about
09:15: "i was thinking all paths would go to one central box and they would be a single box and no line passing though
it. can you draw that?"; answered at 09:26: "lets try that. approves as recommendedd" (questions 1-5, each a). The
record's words:

1. D-6: "one central box per shared gate, with numbered ports (1-6 on each side), nothing drawn inside" (over D-5, D-3
   and today's gate on every path).
2. "the central boxes keep the dashed outline of today's gates" (drawn by the editor, never saved or edited, 16 S72).
3. "the box's header shows what most rows have, and a row that differs gets a short label beside its port" ("4 · not
   active"). The box doesn't split by state.
4. "a row's lights run along its own lines and port, and its 'not run: …' reason sits beside its port. While paused, a
   central Pause box of the same kind appears after the Claim box."
5. "one central Mode box for the lane, and one central Claim box per device"; "The rows are drawn grouped by device."

**Pictures (scope, not pixels):** `claude/plans/2026-12-24-edit-on-screen-mockups/proposal-D-6-central-box-ports.png`
(chosen; README-D.md "D-5 and D-6"); D-3 to D-5 show the open points. D-6 draws a solid outline; answer 2 keeps the
dashed one. The lead's two pictures with every answer applied (README-D.md "D-7 and D-8") are followed here:
`proposal-D-7-central-box-all-answers.png` (the dashed boxes; the top on three lines at the box's top, "Mode: Default",
"active (inherited by Combat)", "5 paths"; "4 · not active"; a Claim box for T.16000M's paths 1-5 and Test Stick's one
path keeping its own Claim gate; straight lines between the boxes) and `proposal-D-8-central-box-paused-live.png`
(paused: a Pause box after the T.16000M Claim box for the same paths, Test Stick's and Combat's single paths with their
own Pause gates, every box after the gates one column further right; Button 3 pressed: green from the control through
points 3 of Mode and Claim up to the Pause box, "3 · not run: paused" in red there, the line out grey). Where D-7 and
D-8 settle a point this contract would otherwise ask, the rule follows them and says so; questions 1 and 4 remain
because D-8 changes what the Stage 1 program does and the user has not answered it yet.

**Words.** The user's word is **central box** ("one central box"). The glossary rejects "port" for a place on a box
(row 284: "port, pin, socket") and "Mode box" (row 295), and "shared" is already the mark of a box two modes reach (16
S69, glossary row 152). So nothing on screen names the new box (its title is the gate's own: "Mode: Default", "Claim",
"Pause"); the spec and Help name it with the lead's draft "a gate drawn once for several paths", and the words table
picks between it and the user's "central box" (L17); its places are numbered "points" *(draft)*; code uses
`CentralGate`, `number` and `left` / `right`, never `port`. The questions to the user say "the central box (D-6)".

**Paths.** `N` = `native/crates`; `core/`, `ui/` = `N/<crate>/src/`; `qml/`, `test/` at the root. Code cited is
**T2** = `E:/RustBuild/wt/pf-trial2` at `f14f81f0e` (read only; the Stage 1 editor with LIVEFIX-4's gate words and
the apisave merge); line numbers drift, re-check before a writer starts. The in-place editing contract is **EDIT** =
`claude/plans/2026-12-24-binding-flow-edit-on-chart-contract.md` as it stands in round 3 (EDIT-CONTRACT-3, 09:47-10:25);
its 6.4 lists the files both contracts touch. The spec is `spec/stage2-answers` at spec pass 4 (`397810cfd`,
`E:/RustBuild/wt/spec-s2`).

---

## 1. Scope

### 1.1 What this group builds

| Ref | What | Spec |
|---|---|---|
| G1 | In each lane, a gate that two or more paths pass is drawn once, as one dashed box in the gate's column (2.1) | 16 S70, S72, S99 |
| G2 | Paths grouped by device in every lane; each path numbered by its place in the lane; numbered points on both sides of each gate drawn once (2.2, 2.3) | 16 S70, S72, S99 |
| G3 | The lines: control → each gate drawn once → its boxes, never through a box; an Xbox-only path round the Claim gate (2.4) | 16 S71, S72 |
| G4 | The gate's top words and a differing path's words (2.5) | 16 S72, S73, S95 |
| G5 | Live lights and "not run: …" per path, on its own points and lines (2.6) | 16 S107, S109 |
| G6 | Hover lights one path in the selection colour, with its tooltip (2.7) | 16 S72 |
| G7 | Hits: the Claim gate's double-click opens that device's Module Setup; points and gates do nothing else (2.8) | 16 S72 |
| G8 | While paused, a Pause gate after Claim, drawn once for a device's two or more paths (2.9, question 1) | 16 S75, S99 |
| G9 | Zoomed out below 60% (2.10, question 2) | 16 S102 |
| G10 | A binding that didn't run lights up to the gate that held it (2.6, question 4) | 16 S107, S109 |

### 1.2 Left to others (seams in section 5)

- **EDIT** owns the box heights (`core/flow_layout.rs` and its row step, EDIT-CORE), `FlowBox.qml` and `flow_hit.js`
  (EDIT-QML), and its new files (`box_lines.rs`, `values.rs`, `boxes_card.rs`, `control_values.rs`, EDIT-RULES).
  `chart.rs`, `status.rs`, `flow_editor_window.rs`, `ui/flow_editor_window/tests.rs`, `FlowLane.qml` and
  `FlowCanvas.qml` are merge-only for both groups (the lead's). This group's lines in all of them are merge-only (4.3).
- **EDIT-SPEC** writes page 16, the glossary and `qml/help/binding_flow_editor.js` first; GATES-SPEC writes the same
  files after it.
- Preview (F, stage 3) lights its presses with the same drawing (16 S239): nothing extra here.

### 1.3 Not built here

- No new control-API id: the Claim gate's double-click still runs `flowEditor.gate.open {start, gate: "claim"}` (13
  S184), with the gate's first path as `start`. Hover is not an action (as today's step-time hover, 16 S111).
- The rows' hover picture on the binding pages (16 S121) draws one binding, one path, so its gates are a path's own, as
  today; S121's new text says so (section 7).
- Nothing is saved: no profile, History, `profile.diff` or Undo change (16 S72).

---

## 2. The rules

### 2.1 When a gate is drawn once (brief item 1)

A **path** is one binding's start (its control box) in a lane, as today (16 S69, S85: a control with several bindings
in a mode has one control box each). A pending control box (16 S63) and the inherited chip (16 S74) are not paths.

| Gate | Drawn once when | Otherwise |
|---|---|---|
| Mode | the lane draws two or more paths (every path of a lane is in the lane's mode, 16 S69) | a one-path lane keeps today's Mode gate on its path |
| Claim | two or more of the lane's paths of one device have a Claim gate; one gate per device (answer 5) | a device with one such path keeps today's Claim gate on that path; a path that ends only at an Xbox pad has none (16 S71; Xbox output has no claims) and no point on any Claim gate (L5) |
| Pause | while paused, two or more of the lane's paths of one device (every path has a Pause gate while paused); one gate per device (L9), after that device's Claim gate (answer 4: "after the Claim box"; D-8) | a device with one path keeps an ordinary Pause gate after its own Claim gate, in its own column (question 1 a) |

- The gates come straight after the control on every path (16 S70): in the model no box can stand between a control
  and its gates (the gates aren't boxes; a start's connections go to its first boxes). So a gate drawn once always
  stands in the column after the controls, and the rule needs no case for "a box before the gates".
- What can happen is a drawing case: a first box moved (saved place) to the left of, or under, the last gate. Its
  connection's own stretch then runs from the gate's right point back to the box's way in, drawn as a line drawn right
  to left is today (`flow_cull.js` `pathOf` :170, `q.x <= p.x`: a straight line); nothing is laid out again.
- A path whose boxes are in another lane (a box two modes reach, 16 S69) is still a path of its own lane; its
  connection leaves its last gate's right point and crosses as today (`flow_cull.js` `crossings` :321).
- A start with no connections out (left after its only box was deleted, 16 S82) is still a path: its points are drawn,
  and no stretch leaves them.

### 2.2 Order and numbers (brief item 2)

- **Order (answer 5; the device order is L1).** In every lane the paths are drawn grouped by device: the devices in the
  order of their first binding in the profile's order, and each device's paths in the profile's order (so a control's
  bindings keep their 16 S21 order). A lane whose paths already come device by device draws as today. Saved places are
  measured from their binding's band (`flow_layout.rs` module doc), so a reordered band keeps its boxes' places.
- **Number (L2).** A path's number is its place among the lane's drawn paths, 1 at the top. It is the same on every
  gate of the lane (point 3 on Mode leads to point 3 on Claim), so a gate that some paths don't pass shows gaps (a
  device's Claim gate for paths 5-6 shows 5 and 6). It means only "this line is path n": it is not the connection order
  number (16 S81) and not a binding number.
- **Never saved (16 S72).** The numbers are drawn only. They change when paths are added, removed, reordered (Move
  Earlier / Later, 16 S21) or filtered (16 S63: "Show Only the Picked Control" numbers that control's paths 1-n). A mode
  switch changes no number and no place (L19).

### 2.3 Place and size (D-6; question 3 a)

| Part | Rule (chart units, `flow_layout.rs` constants) |
|---|---|
| Columns | Mode in the column after the controls (`LEFT + COLUMN`), Claim the next (`+ 2 * COLUMN`), Pause the next while paused (`+ 3 * COLUMN`, question 1 a) |
| Moved controls | when a lane's control boxes don't stand in one column (a saved place), the gates stand one column after the rightmost of their paths' control boxes, as today's gates follow their control (`arrange.rs` `put` :139, the gates :158-162) (L4) |
| Width | `BOX.w` (160), so the columns and today's layout don't change |
| Height | `HEAD` (64: the title, the state line and the count line, D-7) + `POINT_GAP` (20) for each of its paths + `FOOT` (8): `72 + 20n`, where n counts the PLACES from the gate's first path number to its last (last - first + 1), so a path that skips this gate (an Xbox-only path at a Claim gate, L5) keeps its place empty and every point still lines up with the same path's Mode point; six paths give 192 (round 2 check should-fix 1) |
| Points | on the left edge (in) and the right edge (out) at the same y; `POINT_GAP` apart; the first `HEAD + POINT_GAP / 2` (74) below the top, so the point of path number k is at `top + 74 + 20 (k - first)`, placed by its number, not by its order in the gate (the test `an_xbox_only_path_has_no_claim_point` also asserts path 6's Claim point is at its Mode point's height, inside the box) |
| The Mode gate's place | its points' block centred on the middle of its paths' out points (a control box's out point is at `BOX.h / 2` from its top, also on a control box made taller by its values, EDIT 3.11; `flow_hit.js` `outPoints`), so the top sits above the block (D-7); kept no higher than the top of its first path's band |
| A later gate's place (Claim, then Pause) | each of its paths' points at the height of the same path's point on the last gate drawn once before it that the path passes (Mode for an Xbox-only path's Pause point), so the lines between gates are straight (D-7, D-8); an Xbox-only path leaves its place on a Claim gate empty (L5) |
| Two gates in one column | the gates of a column (drawn once, or a path's own) are placed in the order of their first path; one that would come within 8 units of the one above it moves down until 8 units clear, and its lines bend down to it (L3) |
| Lane height | unchanged: a gate of n paths (72 + 20n) is shorter than its n rows (each at least `ROW`, 80; EDIT's taller boxes only make rows taller); a gate moved down past its lane's last row is clamped to it and the test of risk 7 pins that case, so the lane never grows |

### 2.4 The lines (answer 1: no line passing through it)

A path's line is drawn in pieces, each ending at a point, so no line enters a gate drawn once:

1. from the control box's out point to its point on the first gate drawn once;
2. from each such gate's right point to its point on the next one (Mode → Claim → Pause);
3. from the last such gate's right point to each box its start connects to: **this stretch is the connection** (one
   per connection, as today's whole line was).

- Pieces 1 and 2 are drawn lines, not connections: a click there selects nothing (lead's call L10). Piece 3 keeps
  everything a connection has: it is selected by a click (16 S78), lights (16 S107), shows its step time on hover
  (16 S111), its axis value (16 S110) and its order number when its start has two or more connections (16 S81).
- A path's own ordinary gate (its device has one path with a claim) is drawn over its line as today: the line from
  the Mode gate's right point runs under it to the boxes.
- A path with no point on a Claim gate (Xbox only) goes round the Claim gates of its lane: under it when its path's
  row is below the gate's middle, else over it (lead's call L5; 16 S71's new text).
- The lines bend in and out as D-6 draws them (the canvas's existing two-bend line, `pathOf`).

### 2.5 The words (brief item 3)

Every word is made in Rust (`chart.rs` module doc: "every word is made here ... QML only lays them out"), from the one
owner of gate words, `core/binding_summary/gates.rs`.

| Where | Words | From |
|---|---|---|
| Title | "Mode: Default", "Claim", "Pause" | 16 S70, S71, S75 (glossary row 295) |
| State line | what most of its paths have: "active", "not active", "active (inherited by Combat)"; "claimed: T.16000M", "not claimed"; "paused", "runs while paused" (draft) | `gates.rs` texts (S70, S71, S73); Pause: new, draft (L17) |
| Count | **the number of the gate's paths that have the state shown on top**: "6 paths" when all six do; "5 paths" on a gate of six where one differs (D-7); "4 paths" where 4 are inherited and 2 not active (draft; "path" is the spec's and glossary's word, row 295) | D-6, D-7; L7; draft |
| Top | three lines at the box's top: the title, the state, the count (D-7); the state elided to the width; the gate's tooltip gives the whole top: "Mode: Default · active (inherited by Combat) · 5 paths" | D-7; L7 |
| A path that differs | "<n> · <its state>" in place of the left number: "4 · not active", "5 · not claimed", "3 · runs while paused"; elided to the gate's width, the whole words in its tooltip | answer 3; L8 |
| Ties | when no state has most paths, the top path's state is the top's, and the count is the number with that state | lead's call L6 |

- So the count never says how many points the gate has (the points show that); it says how many paths the top's words
  are true for, and every other path carries its own words.
- The Pause gate's words are new: `gates.rs` today gives Pause no line (`Gates.pause: bool`, :55-56; QML writes
  "Pause", `FlowGate.qml:143`). While paused a path says **paused**, and a path that leads to a box that keeps running
  while paused (the registry's `runs_while_paused`, 16 S75, 06 S36) says **runs while paused** (draft words, L17).
- The top sits at the top of the box (D-7, D-8; D-6 centred it between the points), so each path's words have a line
  of their own.
- A mode switch (16 S95) changes the tops' and paths' words and states, never a place or a number (L19).

### 2.6 Live (brief item 4; 16 S107-S109; Trace's words)

`lights_json` (`ui/flow_editor_window/lights.rs`) keeps its shape: `boxes` lists the starts that ran, `gates` lists
`{start, gate, text}` for a binding that didn't run, `connections` the connections taken.

| On a gate drawn once | Drawn |
|---|---|
| a path whose start is lit and whose gate has no words (`flow_lights.js` `gateLit` :92-94) | its point on each side, its number and its pieces 1-2 into and out of the gate in green; piece 3 lights by its connection's light as today |
| a path with words on this gate (`gateText` :76-78) | its left point and number red, "<n> · not run: another mode" in place of its left number (the reason replaces its state words while lit, 2 s), the whole words in the tooltip; its right point and everything after it grey |
| the gate's outline, title, state line and the other paths | stay as they are (answer 4); today a path's own gate frame turns red or green (`FlowGate.qml:62-80`, the colour :69), which stays for a path's own gates |

- **A binding that didn't run (question 4 a, D-8).** Its control, and its points and pieces on the gates before the
  one that held it, light green up to that gate's left point, which is red with the reason; its connections stay grey.
  So D-8's paused press shows green from Button 3 through points 3 of Mode and Claim to "3 · not run: paused" on the
  Pause gate. The same rule holds for a path's own gates (a one-path lane). Today a binding that didn't run lights
  nothing but its gate's reason (`lights.rs:186-200`; `lights/tests.rs:574-583`, "nothing else lights"). Rust gives the
  words and which gate held it (`lights_json` adds the start with `"held": "mode" | "pause"` to `boxes`);
  `flow_lights.js` `gateLit` lights a gate only when no gate at or before it in Mode, Claim, Pause order holds words.
  `flow_lights.js` is not named by EDIT; it may be Preview's (F): its lines are merge-only (4.3).
- **Which gate holds the reason** (16 S109 new text, lead's call L13): "not run: paused" on the Pause gate, every
  other reason ("another mode", "out of range", "left out (…)") on the Mode gate. Today's code puts every reason on the
  Mode gate (`lights.rs:195-199`, `"gate": "mode"` :197), and QML draws it after the Pause chip on the gate that
  carries it (`flow_cull.js` `gatesOf` :250-276, `words`); the Pause gate is in the chart now (question 1), so its
  reason goes there, in a one-path lane too, and each gate draws its own kind's words.
- **The note band** (LIVEFIX-4: `Cull.NOTE_TOP`, `NOTE_H` :473-476, `wordRects` :558, `FlowGate.qml:152-168`) stays for a path's
  own gates: their "not run: …" is drawn in the band under the row, now after no chip. On a gate drawn once the words
  are inside the box beside the point (answer 4), so they take no band room and `wordRects` leaves them out.
- The words are the reason record's (`Reason::words`, `path_record.rs:175-189`), so the chart and Trace's Path row say
  the same (16 S109). A quick tap (16 S107) merges gates by `start/gate` as today (`tap_lights_json`).

### 2.7 Hover (brief item 4; lead's call L12)

- Pointing at a control box whose path meets a gate drawn once, at one of the path's points, or at its pieces 1-2
  lights that one path in the selection colour (`Style.accent`): the control's out point, its pieces, its points and
  numbers, its connections' stretches and their boxes' ways in. One path at a time; the pointer leaving puts it back.
  The selection colour, because green means lit and red stopped (16 S68; README-D "Details decided for the pictures (to
  check with the user)": "Hover lights the path in the selection blue"; the user has not answered it, so it is L12).
- Its tooltip (Rust's words, draft): "T.16000M · Button 3 → Send OSC (through Mode: Default and Claim)"; while paused
  "(through Mode: Default, Claim and Pause)"; several first boxes "→ Send OSC, Tempo"; a path that differs adds a
  second line with its words ("Mode: not active"). The control is named as its box names it, each box by its shown
  name (`Names::name`).
- Pointing at the gate away from a path shows the gate's whole top (2.5).
- On a lit path (a press within 2 s) the light wins on its own points; hover still outlines the rest.

### 2.8 Hits and actions (brief item 5)

| Gesture | On a gate drawn once | Why |
|---|---|---|
| Double-click on a Claim gate | opens that device's Module Setup: `flowEditor.gate.open {start: <the gate's first path>, gate: "claim"}` (the device of every path of the gate is the same) | 16 S72; answer 5 |
| Double-click on a Mode or Pause gate | nothing | as today (`flow_drag.js` `doubleClick` :243-249) |
| Press or click on a gate or a point | nothing: no selection, no connection drag (the gates take no connections, 16 S72) | as today, a press on a gate is idle (`flow_drag.js` `press` :197) |
| Right-click | no menu | as today (`menuContext` :252) |
| Drop of a library item | refused, as on a gate (`dropTarget` :168) | 16 S200 |
| Band select (`select.area`) | never selects a gate | gates aren't boxes |
| Keyboard | no focus: the keyboard moves by neither box nor point. The chart has no keyboard focus between boxes today (Enter edits the one selected box, `FlowCanvas.qml:501-506`; EDIT adds F2 and Tab inside one box's values); a gate drawn once is not a box you select (16 S72; EDIT round 3 ruling 6: the gates and the central gate boxes are not boxes, nothing in them is edited in place) | lead's call L11 |

### 2.9 While paused (answer 4; question 1 a)

- While the profile is paused, every lane gets a third gate column: the Pause gate stands after Claim (drawn once
  for two or more paths of a device, after that device's Claim gate; on its path for a device with one path), and every
  action box of the chart is drawn one column (`COLUMN`) further right (D-8 draws exactly this). Control boxes, the
  inherited chip and the pending control box stay. Two or more Xbox-only paths of a device (no Claim gate) get one
  Pause gate drawn once in the same column (L9).
- Nothing saved moves: the shift is a drawn offset. `gather` writes the shifted places into `laid.places` and records
  the shift in `laid.shift_x`; `Laid::saved_place` takes it off, and chart_json's box `origin` carries it (`origin.x`;
  the canvas sends drawn minus origin, D-BINDING-FLOW-STAGE1-OVERNIGHT question 16), so a box moved while paused (16
  S93) saves the place it would have unpaused. Align and Distribute read `laid.places` (`edits.rs:789-797`) and save
  through `save_drawn` → `saved_place` (:800-808); `select.area` compares `laid.places` with the drawn rectangle
  (`flow_editor_window.rs:698-707`); so all of them see the drawn places and save the unshifted ones (risk 1, 6.3).
  Tidy answers saved places from a layout with no shift (`flow_layout::tidy`), so it is unchanged.
- On Resume the chart is made again (`Chart::made_for`, `chart.rs:121-123`) and the boxes move back.
- The small Pause chip drawn under the last gate today (`FlowGate.qml:116-150`, `paused` :32; `flow_cull.js` `gatesOf`
  :250-276's `pause` flags) is deleted: the Pause gate is a gate of its own in every lane.

### 2.10 Zoomed out (16 S102; question 2 a)

Below 60% a gate drawn once keeps its place and size and shows only its title ("Mode", "Claim", "Pause"); its points
stay, without numbers or path words; lights and hover still colour its points. A one-path lane's gates fold into
today's "Mode · Claim" chip; while paused its Pause gate joins the chip, which then spans the three columns and reads
"Mode · Claim · Pause" ("Mode · Pause" for an Xbox-only path) (lead's call L22).

---

## 3. Data shapes (brief item 6)

### 3.1 Places (`core/flow_layout/central.rs`, new; core crate, GATES-LAYOUT)

```rust
/// Which gate (16 S70, S71, S75). The order is the drawing order left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GateKind { Mode, Claim, Pause }

/// What the places need to know of one drawn path, in its lane's drawing order.
pub struct GateRow {
    pub start: BoxId,
    /// The device as `normalize_uuid` writes it: Claim gates are per device (answer 5).
    pub device: String,
    /// The path has a Claim gate (16 S71: none when it ends only at an Xbox pad).
    pub claim: bool,
}

/// A gate drawn once for several paths of one lane: never saved (16 S72).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CentralGate {
    pub kind: GateKind,
    /// An index into `Laid::lanes`.
    pub lane: usize,
    /// The device of a Claim or Pause gate; None for Mode.
    pub device: Option<String>,
    pub place: Place,
    pub size: Size,
    /// Its paths, top to bottom.
    pub rows: Vec<CentralRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CentralRow {
    pub start: BoxId,
    /// The path's place among the lane's drawn paths, 1 at the top (2.2); drawn only.
    pub number: u32,
    /// Its point on the gate's left edge (in) and right edge (out), drawn places.
    pub left: Place,
    pub right: Place,
}

pub const POINT_GAP: i32 = 20;
pub const HEAD: i32 = 64;
pub const FOOT: i32 = 8;

/// 2.1-2.3 and 2.9: the gates drawn once of a laid-out chart, from its drawn paths (`rows`, in each lane's drawing
/// order), and while `paused` the Pause column: every action box's drawn place in `laid.places` moves one column right
/// (recorded in `laid.shift_x`, so `Laid::saved_place` takes it off) and the Pause gate place of a device's one path
/// goes in `laid.pause_gates`. A path's own gate that would overlap a gate above it in its column moves down in
/// `laid.gates` (2.3). Writes `laid.central`. Same input, same output.
pub fn gather(laid: &mut Laid, rows: &[GateRow], paused: bool);
```

Fields added to `Laid` (`core/flow_layout.rs`, EDIT-CORE's file: merge-only lines, 4.3); `Laid` derives `Default`
(:85), so `arrange.rs`'s `Laid::default()` is unchanged:

```rust
pub central: Vec<CentralGate>,            // the gates drawn once, lane by lane: Mode, then Claim and Pause by device
pub pause_gates: HashMap<BoxId, Place>,   // the Pause gate of a device's one path while paused
pub shift_x: HashMap<BoxId, i32>,         // a box's drawn x less its laid-out x (COLUMN while paused, else absent)
```

and `Laid::saved_place` subtracts `shift_x` from `x`. The grouping by device (2.2) is in `core/flow_layout/lanes.rs`
`shown_lanes` (GATES-LAYOUT): a stable order of each lane's `starts` by its device's first start in the profile.

### 3.2 Words (`core/binding_summary/central.rs`, new, and `gates.rs`; core crate, GATES-TEXT)

```rust
// gates.rs (changed)
pub struct Gates {
    pub mode: GateText,
    pub claim: Option<GateText>,
    /// Some while the profile is paused (16 S75): "paused" (state "not active"), or "runs while paused" (state
    /// "active") when the path reaches a box whose declaration runs while paused. Was `pause: bool`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause: Option<GateText>,
}

// central.rs (new)
/// The top of a gate drawn once (2.5).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CentralTop {
    pub title: String,        // "Mode: Default" | "Claim" | "Pause"
    pub state: GateText,      // what most paths have; a tie: the top path's
    pub count: String,        // the number of the gate's paths that have `state`: "6 paths", "5 paths", "4 paths"
    pub tip: String,          // "Mode: Default · active (inherited by Combat) · 5 paths"
}
/// One path's words on it: "" when it says what the top says, else its own ("not active").
pub struct CentralWords { pub start: BoxId, pub state: GateText, pub label: String }

/// `rows` are the gate's paths top to bottom with their own gate words (from `gates_in`).
pub fn central_words(kind: GateKind, mode: &str, rows: &[(&str, &GateText)]) -> (CentralTop, Vec<CentralWords>);

/// 16 S109 (new text): the gate that holds a binding's "not run" reason: Pause for `Reason::Paused`, else Mode.
pub fn holding_gate(reason: &Reason) -> GateKind;
```

### 3.3 chart_json (`ui/flow_editor_window/central_json.rs`, new; ui crate, GATES-CHART)

A lane gains `central` (absent when the lane has none); a binding in a gate drawn once loses that kind from
`gate_places` and gains `through`. The example is six paths (2.3: height 72 + 20 × 6 = 192; the gate's top at y 132,
so point 3 is at 132 + 74 + 40 = 246):

```
lane: { ..., "central": [
  { "kind": "mode", "device": null, "gate": 0,
    "place": {"x": 224, "y": 132}, "size": {"w": 160, "h": 192},
    "title": "Mode: Default", "state": {"text": "active", "state": "active"}, "count": "6 paths",
    "tip": "Mode: Default · active · 6 paths",
    "rows": [ {"start": "s3", "number": 3, "left": {"x": 224, "y": 246}, "right": {"x": 384, "y": 246},
               "state": "active", "label": "",
               "tip": "T.16000M · Button 3 → Send OSC (through Mode: Default and Claim)"} , ... ] },
  { "kind": "claim", "device": "<guid>", "gate": 1, ... } ] }

binding: { ..., "gate_places": { /* only the kinds it does not pass once; "pause" for a one-path lane while paused */ },
  "through": [ {"kind": "mode", "gate": 0, "number": 3, "left": {...}, "right": {...}},
               {"kind": "claim", "gate": 1, "number": 3, "left": {...}, "right": {...}} ] }

box: { ..., "origin": {"x": 200, "y": <band top>} }   // x is laid.shift_x (COLUMN while paused), else 0
```

`label` is the path's whole words when it differs ("4 · not active"), else "" (QML shows the number). `gate` is the
index in the lane's `central`. The row tooltip and every word are Rust's.

```rust
pub struct CentralJson { /* per lane: Vec<Value>; per start: through, the kinds it passes once */ }

/// Reads each drawn path's gates (`gates_in`, the chart's own call, `chart.rs:378-394`), makes the GateRows in each
/// lane's drawing order (`laid.members`, by band top), calls `flow_layout::central::gather(laid, ..)` and the words.
pub fn build(model: &ProfileModel, graph: &FlowGraph, laid: &mut Laid, names: &Names, known: &Known) -> CentralJson;
impl CentralJson {
    pub fn lane(&self, lane: usize) -> Option<Value>;
    /// Takes the kinds `start` passes once out of `gate_places`, adds a one-path Pause place, answers `through`.
    pub fn binding(&self, start: &str, gate_places: &mut Map<String, Value>) -> Option<Value>;
}
```

### 3.4 QML (GATES-QML)

- `qml/flow_central.js` (new, pure, `.pragma library`): `gatesOf(lane, layout, chips)` (the lane's gates drawn once
  as made), `throughOf(binding)`, `rowPieces(binding, startNode, layout)` (pieces 1-2 as `[{start, pts}]`),
  `outOf(binding)` (where a connection from that start begins: the last `through` right point, else null),
  `hitAt(gates, px, py, radius)` (`{kind: "central", gate}` or `{kind: "centralPoint", gate, start, side}`),
  `pieceAt(pieces, px, py, tol)` (`{kind: "row", start}`), `routeRound(pts, gates)` (2.4's Xbox case), `rects(gates)`.
- `qml/FlowCentralGate.qml` (new): the dashed box (the gate's `Shape`, 4-on 3-off, `FlowGate.qml:62-80`'s look), the
  title, the state and the count lines, each path's number on both sides or its words on the left, its points;
  properties `gate`, `zoom`, `chip`, `hoverStart`, `lit(start)`, `note(start)`. objectNames:
  `flowCentralGate:<lane>:<kind>:<device>`, `flowCentralTitle`, `flowCentralState`, `flowCentralCount`,
  `flowCentralPoint:<start>:<kind>:left|right`, `flowCentralWords:<start>:<kind>`.
- The pieces are drawn with `FlowConnection.qml` unchanged (`connectionId: ""`, objectName `flowRowLine:<start>:<i>`,
  `selected` for hover, `lit` for the light).

---

## 4. Owners and files

One owner per file; program files under 1,500 lines, tests under 2,000, split by subject; every report gives before and
after line counts. Writers do not build or run cargo (batch build). Every commit has `Spec: 16 S70-S73, S75, S95, S99,
S102, S107, S109, S121 (D-BINDING-FLOW-CENTRAL-GATES)` and the Co-Authored-By line. No TMP or ONE-TIME code is
planned.

### 4.1 New files

| File | Owner | Holds | Planned size |
|---|---|---|---|
| `core/flow_layout/central.rs` | GATES-LAYOUT | 3.1: `GateKind`, `GateRow`, `CentralGate`, `CentralRow`, the constants, `gather` | ~300 |
| `core/flow_layout/tests_central.rs` | GATES-LAYOUT | 6.1 | ~440 |
| `core/binding_summary/central.rs` | GATES-TEXT | 3.2: `CentralTop`, `CentralWords`, `central_words`, `holding_gate` | ~140 |
| `core/binding_summary/tests_central.rs` | GATES-TEXT | 6.2 | ~260 |
| `ui/flow_editor_window/central_json.rs` | GATES-CHART | 3.3 | ~320 |
| `ui/flow_editor_window/tests_central.rs` | GATES-CHART | 6.3 (the Stage 1 fake env of `tests.rs`) | ~520 |
| `qml/FlowCentralGate.qml` | GATES-QML | 3.4 | ~240 |
| `qml/flow_central.js` | GATES-QML | 3.4 | ~240 |
| `test/qml/gremlin_style/tst_flow_central_gates.qml` | GATES-QML | 6.4 | ~380 |
| `test/behaviour/test_flow_central_gates.py` | GATES-E2E | 6.5 | ~320 |

### 4.2 Existing files changed (owned)

| File (T2 lines) | Owner | Change |
|---|---|---|
| `core/flow_layout/lanes.rs` (134) | GATES-LAYOUT | `shown_lanes`: each lane's `starts` in device groups (2.2), stable; the inherited list unchanged. Not named by EDIT (its 6.4 lists no line here); if EDIT-CORE needs one it is merge-only from its report |
| `core/binding_summary/gates.rs` (180) | GATES-TEXT | `pause: Option<GateText>` and `pause_gate(graph, start, paused)` over `graph.reach` and `action_registry::get(..).runs_while_paused`; `bool` users follow (the hover picture reads `gates.pause` as a truth value, `BindingHoverPicture.qml:166`, unchanged) |
| `core/binding_summary/tests_paths.rs` | GATES-TEXT | the pin of 6.6 (:396, :403) |
| `qml/FlowGate.qml` (168) | GATES-QML | a `"pause"` gate kind titled "Pause" with its line (`title` :41-42); the under-gate Pause chip (:116-150) and `paused` (:32) deleted (made unused), `wordsWidth` (:52) and the note's x (:157) lose their `paused` parts; the folded chip's words while paused (L22) |
| `qml/flow_cull.js` (670) | GATES-QML | `gatesOf` (:250-276) adds a one-path `pause` gate in its own column, drops the `pause` flags, and each gate's `words` becomes its own kind (lights_json gives "not run: paused" to the Pause gate, L13; the folded chip all three); `visible` (:279) makes `central` and `pieces` per lane; `pathOf` (:170) starts a connection at `Central.outOf(..)` when there is one (`crossings` :321 too); `hitAt` (:366) asks `Central.hitAt` / `pieceAt` after nodes and before gates; `wordRects` (:558) leaves gates drawn once out (2.6); `pathRect` (:588) adds the path's points, not whole gates (L14). Not named by EDIT as an owner; EDIT-QML's `node.h` lines here (EDIT 6.4) are merge-only from its report |
| `test/qml/gremlin_style/tst_flow_lane_words.qml` (824) | GATES-QML | the pins of 6.6 (the Pause chip and the paused words); not named by EDIT |

### 4.3 Merge-only lines (the lead's; each file has another owner, or is merge-only for both contracts)

| File | Lines (from the writer's report) |
|---|---|
| `core/flow_layout.rs` (EDIT-CORE's) | `pub mod central;` and `pub use central::{CentralGate, CentralRow, GateKind, GateRow};` beside `mod arrange;` (:20-22); the three `Laid` fields of 3.1 (:85-105); `saved_place` `x: drawn.x - self.shift_x.get(id).copied().unwrap_or(0)` (:139-145); `#[cfg(test)] mod tests_central;` (:271-274). ~12 lines, merged after EDIT-CORE's (EDIT merge step 4) |
| `core/binding_summary.rs` | `mod central; pub use central::{central_words, holding_gate, CentralTop, CentralWords};`; `#[cfg(test)] mod tests_central;` beside :24-26 |
| `ui/flow_editor_window/chart.rs` (merge-only for both contracts, EDIT 2.3 and 6.4) | `build` (:402-404): `let (graph, mut laid) = lay_out(..)` then `let central = central_json::build(model, &graph, &mut laid, &names, known);`; the lane entry (:435-451) `if let Some(c) = central.lane(index) { entry["central"] = c; }`; `binding_json` (:626-668) takes `&CentralJson`, calls `central.binding(&start.start, &mut gate_places)` and writes `"through"`; `size_json` (:546-558) also covers `laid.central` (each gate's own size) and `laid.pause_gates`; the box origin where `BoxParts` is made (:485-488) `x: laid.shift_x.get(id).copied().unwrap_or(0)`. ~15 lines, after EDIT's (E-1) |
| `ui/flow_editor_window.rs` (merge-only for both) | `mod central_json;` beside :15-24; `#[cfg(test)] mod tests_central;` beside :22-24 |
| `ui/flow_editor_window/lights.rs` | :186-200, a binding that didn't run: `gates` gets `"gate": binding_summary::holding_gate(&reason.why)` (serialised "mode" / "pause", in place of `"mode"` :197) and, under question 4 a, `boxes` gets `{"id": start, "held": <that gate>}` (~6 lines, in GATES-CHART's report) |
| `qml/flow_lights.js` | under question 4 a: `gateLit` (:92-94) false when this gate or an earlier one (Mode, Claim, Pause) holds words for the start; `boxState` (:35) "lit" for a `held` start (2-4 lines, in GATES-QML's report) |
| `ui/flow_editor_window/tests.rs` (merge-only for both), `lights/tests.rs` | the pins of 6.6 (GATES-CHART's report) |
| `ui/binding_pages/control_layout/hover.rs` | the pin of 6.6 (:156), in GATES-TEXT's report (its `gates.rs` change makes it fail); the file has no Stage 2 owner |
| `qml/FlowLane.qml` (merge-only for both) | after the connections Repeater (:79-96): `Repeater { model: _lane.made.pieces; delegate: FlowConnection {...} }` and `Repeater { model: _lane.made.central; delegate: FlowCentralGate {...} }`; the FlowGate delegate (:98-113) loses `paused` (:110) |
| `qml/FlowCanvas.qml` (merge-only for both) | `property string hoverStart`; `function centralLit(start, kind)`, `centralNote(start, kind)` (Lights' `gateLit` / `gateText`); in `onPositionChanged` (:594-603): a hit of kind `centralPoint`, `row`, a start whose binding has `through`, or `central` sets `hoverStart` and the tip (the row's or the gate's); `onExited` (:604) clears it. EDIT's lines in the same handler are merged first (E-8) |
| `qml/flow_drag.js` | `doubleClick` (:243-249): `if (hit.kind === "central" && hit.gate.kind === "claim") return { id: "gate.open", args: { start: hit.gate.rows[0].start, gate: "claim" } }` |
| `qml/FlowBox.qml` (EDIT-QML's) | `property bool pathHover: false` and the out point drawn in `Style.accent` while it is true (3 lines); FlowLane passes `pathHover: _lane.canvas.hoverStart === modelData.id`; merged after EDIT-QML's (EDIT merge step 4) |

---

## 5. Seams

### 5.1 With the in-place editing contract (EDIT, round 3; its 6.4 is the same list from its side)

| # | File or seam | EDIT gives / owns | This group gives / needs |
|---|---|---|---|
| E-1 | `ui/flow_editor_window/chart.rs` | **merge-only for both contracts** (EDIT 2.3, round 2 ruling 3). EDIT's lines (EDIT merge step 1): `box_json`'s `"line"` (:745) becomes `"lines"` and `"h"` from EDIT-RULES' `box_lines::box_lines_json`, `control_json` (:603-624) writes the control box's `"lines"` and `"h"` from `box_lines::control_lines_json`, `size_json` (:546-558) and the layout input (`"layout"` :525) take each box's `h`, and `lone_box_line` gets `// TEMP (TMP-1254)`. Nothing is deleted in EDIT's batch: `box_line` (:199), `lone_box_line`, `settings_line` (:236) and `curve_words` (:269) stay until EDIT's merge step 3 (after How it flows moves to `box_lines`), which deletes them | ~15 merge-only lines (4.3), merged at EDIT's step 4, after its step 1. None of them touches `box_json`, `box_line`, `lone_box_line`, `settings_line`, `curve_words` or `how_it_flows.rs`, so EDIT's step 3 can come before or after them. **Shared function, `size_json`:** EDIT's line first (each box's own `h` in place of `BOX.h`), then this group's (a loop over `laid.central` with each gate's own `size`, and `laid.pause_gates` at `BOX`); the shifted action boxes are already in `laid.places`. The box `origin.x` line is where `BoxParts` is made (:485-488), not in `box_json` |
| E-2 | `ui/flow_editor_window/status.rs` | merge-only for EDIT (the lead's: the editing and selected words, made in EDIT-RULES' files) | nothing: the status bar is unchanged by gates drawn once (hover gives a tooltip, not a status line) |
| E-3 | `core/flow_layout.rs` | EDIT-CORE owns (`LayoutInput.heights`, `BOX`, `ROW`, the row step) | ~12 merge-only lines, merged after EDIT-CORE's. `central.rs` reads only drawn places and band tops, so taller action boxes change nothing here. A control box with values grows by 16 per value line (EDIT 3.11, round 3 ruling 5), but its out point stays at `BOX.h / 2` from its top, so a path's start point is where 2.3 assumes; only the band's row step follows the taller box, which spreads the out points and so the Mode gate's centre (2.3's rule covers it) |
| E-4 | `core/flow_layout/arrange.rs` | EDIT-CORE's, if the row step lives there (its report says) | nothing; `gather` runs after `lay_out` |
| E-5 | `qml/flow_hit.js` | EDIT-QML owns (`node.h`, `valueAt`) | nothing: this group's hits live in `flow_central.js` |
| E-6 | `qml/flow_cull.js` | not owned; it reads `layout.box.h` in several places, which a taller box needs as `node.h` (EDIT 6.4 lists them) | GATES-QML owns it; EDIT-QML's `node.h` lines come as merge-only lines in its report |
| E-7 | `qml/FlowBox.qml` | EDIT-QML owns | the 3-line `pathHover` out point (4.3), merged after EDIT-QML's |
| E-8 | `FlowLane.qml`, `FlowCanvas.qml`, `ui/flow_editor_window.rs`, `ui/flow_editor_window/tests.rs` | merge-only for both groups (EDIT: the FlowBox delegate's `editable` and open value; F2, the value press, the double-click away from values and the overlay; the mods, `Dialog::Boxes`, `value_edit`; `value_facts` on the Fake and the `"line"` read) | the lead merges both groups' lines, EDIT's first; `FlowCanvas.qml`'s one `onPositionChanged` holds both groups' lines. GATES-CHART's `tests_central.rs` uses the Fake of `tests.rs` as it is after EDIT's `value_facts` line |
| E-9 | Gates and values | EDIT 1.3 and round 3 ruling 6: the gates, and the central gate boxes, are not boxes; nothing in them is edited in place; a double-click on a Claim gate or a central Claim box opens Module Setup (16 S72) | gates drawn once hold no values; F2 and Tab never stop on them (2.8) |
| E-10 | Page 16, the glossary and `qml/help/binding_flow_editor.js` | EDIT-SPEC writes first (EDIT merge step 0) | GATES-SPEC writes after EDIT-SPEC's commit (same files; one writer at a time); EDIT-SPEC's S102 sentence (E1: "chips still title only") and question 2's clause go into one S102 |
| E-11 | `Names::name`, `Known` (chart.rs) | EDIT keeps them | `central_json.rs` uses them read-only |
| E-12 | `core/health.rs` | EDIT-CORE owns it in EDIT's batch (round 3 ruling 1: the Used twice move to `core/health/used_twice.rs`) | nothing: Health reads the profile, and gates are never saved |
| E-13 | Files only this group touches | — | `core/flow_layout/lanes.rs`, `flow_cull.js`, `flow_lights.js`, `lights.rs`, `tst_flow_lane_words.qml`, `hover.rs` are named by neither EDIT's owners nor its merge-only lines. No file is owned by both contracts |

### 5.2 Others

| Seam | Note |
|---|---|
| `lights.rs`, `lights/tests.rs`, `flow_lights.js` | may be contract F's (Preview, 16 S239: the same drawing): merge-only lines and one pin (4.3, 6.6); Preview's lights then follow the same lit-up-to rule |
| `tst_flow_canvas.qml`, `tst_flow_canvas_view.qml` | their hand-made charts give every path its own gates, which Rust now makes only for a one-path lane; they stay valid input and keep passing. The 500-binding view test (16 S103) should get a fixture with gates drawn once so the frame figure measures what the program draws: a follow-up for that file's owner, routed by the lead |
| The binding pages' hover picture (`hover.rs`, `BindingHoverPicture.qml`) | one binding, one path: its gates are a path's own (16 S121's new text); only the `pause` pin changes (6.6) |
| Search, Health, the converter, History | read the profile only; gates are never saved |

---

## 6. Tests (brief item 8)

Every program change starts with its failing test. Rust tests are plain `cargo test -p <crate>` tests; writers write
them without cargo and say, per test, why it fails on the old code. Tests in a new module don't compile on the old
code; the ones marked **(compiles on T2)** use only today's API and fail there, so the batch builder's old-code proof
runs them; one marked **guard** passes on T2 on purpose.

### 6.1 GATES-LAYOUT (`core/flow_layout/tests_central.rs`)

| Test | Checks | Fails on T2 because |
|---|---|---|
| `six_paths_of_one_device_get_one_mode_and_one_claim_gate` | 6 starts of one device in Default: two gates (Mode, Claim) at `LEFT + COLUMN` / `+ 2 * COLUMN`, width `BOX.w`, height `HEAD + 6 * POINT_GAP + FOOT` (192), numbers 1-6 top to bottom, left / right points 20 apart, the first 74 below the top, centred on the out points | no `central` |
| `a_one_path_lane_keeps_its_own_gates` | one start: `laid.central` empty, `laid.gates` as today | as above |
| `claim_gates_are_per_device_and_need_two_paths` | 5 paths of A and 1 of B: one Mode gate of 6; one Claim gate for A's 5; B's path has none in `central` and keeps `laid.gates` | as above |
| `an_xbox_only_path_has_no_claim_point` | path 3 with `claim: false`: the Claim gate holds 1, 2, 4, 5, 6 (the numbers keep the lane's order) | as above |
| `paths_are_grouped_by_device` (**compiles on T2**) | profile order A1, B1, A2: bands A1, A2, B1; a saved place keeps its offset from its band | `shown_lanes` keeps the profile's order (asserts on `lay_out`'s places only) |
| `gates_follow_the_rightmost_moved_control` | one start saved at `LEFT + 40`: both gates 40 to the right | no `central` |
| `paused_adds_a_pause_column_and_saved_places_do_not_move` | paused, D-8's lane (5 paths of T.16000M, 1 of Test Stick): a Pause gate at `+ 3 * COLUMN` for paths 1-5, each point at its Claim point's height; Test Stick's path in `pause_gates`; every action box's `laid.places` x `COLUMN` to the right; `saved_place(id, drawn)` equals the unpaused saved place | as above |
| `an_xbox_only_paths_pause_point_follows_its_mode_point` | paused, path 3 with `claim: false`: its Pause point at its Mode point's height | as above |
| `later_gates_keep_each_paths_height` | D-7's lane: the T.16000M Claim gate's points 1-5 at the Mode gate's points 1-5 heights (straight lines) | as above |
| `a_gate_moved_down_stays_inside_its_lane` | two devices of 2 paths each at the lane's foot: the second Claim gate 8 below the first and not past the last row (risk 7) | as above |
| `numbers_follow_the_filter` | `Shown::Control` of a control with two bindings: numbers 1-2 | as above |
| `the_same_chart_gives_the_same_gates` | two runs over one input are equal | as above |
| `gates_in_one_column_never_overlap` | two devices with saved starts that would put their Claim gates over each other, and a one-path device's own Claim gate just under a gate drawn once: each lower one 8 clear (2.3) | as above |

### 6.2 GATES-TEXT (`core/binding_summary/tests_central.rs`)

| Test | Checks | Fails on T2 because |
|---|---|---|
| `the_top_says_what_most_paths_have_and_a_differing_path_has_its_words` | Combat current, Default's 6 paths, 4 inherited by Combat and 2 that Combat binds itself: top "active (inherited by Combat)", count **"4 paths"** (the number with the top's state, 2.5), paths 5 and 6 "not active" | no module |
| `a_tie_takes_the_top_paths_state` | 2 against 2: the top path's state, count "2 paths" | as above |
| `the_pause_gate_says_paused_or_runs_while_paused` | paused: a path to Pause and Resume says "runs while paused" (state active), another "paused"; not paused: `pause` is None | `pause` is a bool |
| `paused_is_held_by_the_pause_gate` | `holding_gate(Paused)` is Pause; `AnotherMode`, `OutOfRange`, `LeftOut` are Mode | no module |

### 6.3 GATES-CHART (`ui/flow_editor_window/tests_central.rs`; the real chart path, `FlowEditor::chart_json`)

| Test | Checks | Fails on T2 because |
|---|---|---|
| `six_bindings_in_a_lane_draw_one_mode_and_one_claim_gate` (**compiles on T2**) | `lanes[0].central` has a Mode and a Claim entry of 6 rows numbered 1-6; no binding has `gate_places.mode` or `.claim`; each binding's `through` has two entries | no `central`; every binding has its own `gate_places` |
| `a_lane_with_one_binding_draws_todays_gates` (**guard**, compiles on T2) | one binding: no `central`, `gate_places.mode` and `.claim` as today | passes today on purpose |
| `the_top_and_path_words_while_a_child_mode_is_current` (**compiles on T2**) | Combat current: the Mode gate's `state.text` is "active (inherited by Combat)"; path 4's `label` "4 · not active" | no `central` |
| `two_devices_get_a_claim_gate_each_and_paths_grouped` (**compiles on T2**) | A's paths first, then B's; a Claim gate for each device with two or more | as above |
| `the_path_tip_names_where_it_goes` (**compiles on T2**) | "… · Button 3 → Send OSC (through Mode: Default and Claim)" | as above |
| `paused_draws_a_pause_gate_and_a_move_keeps_the_saved_place` (**compiles on T2**) | `env.paused`: a Pause entry in `central`, every box's `origin.x` is 200, `flowEditor.box.move` of a box (drawn place minus origin, as the canvas sends) saves its unpaused place (`bindings.get`'s place) | no Pause entry; `origin.x` is 0 |
| `not_run_paused_is_on_the_pause_gate` (**compiles on T2**) | `lights_json` of a record with `Reason::Paused`: `{"gate": "pause"}` | today `"gate": "mode"` (`lights.rs:197`) |
| `a_binding_that_did_not_run_lights_up_to_the_gate_that_held_it` (**compiles on T2**; question 4 a) | the same record: `boxes` holds `{"id": "s3", "held": "pause"}`; with `Reason::AnotherMode`, `"held": "mode"` | today the start is left out of `boxes` (`lights.rs:186-200`) |
| `while_paused_select_area_and_align_use_the_drawn_places` (**compiles on T2**; risk 1) | `env.paused`, a lane of two bindings each ending at one box with no box in the column after it: (1) `select.area` over the rectangle where the first box is drawn while paused (its unpaused laid-out x + `COLUMN`, `BOX` size) selects exactly that box; (2) Align Left of the two boxes (`edits.rs:789-808`) saves (`bindings.get`) the places Align gives unpaused, and chart_json draws each box `COLUMN` right of its saved x | nothing is drawn shifted on T2: the rectangle 200 right of the box meets no box (it selects nothing), and the drawn x equals the saved x |

### 6.4 GATES-QML (`test/qml/gremlin_style/tst_flow_central_gates.qml`; the offscreen platform asserted first)

Over a chart_json in the new shape (copied from a GATES-CHART test's answer, kept beside it as a fixture): one
`flowCentralGate:0:mode:` with its `flowCentralTitle`, `flowCentralState` and `flowCentralCount`; points left and right
numbered 1-6; no line drawn inside the gate (every `flowRowLine:*` and `flowConnection:*` point lies outside its
rectangle); a connection from a start that passes once begins at its last right point; an Xbox-only path's line stays
outside the Claim gate; hover on a point, a piece and the control box sets `hoverStart` and shows the row's tip, and
leaving clears it; `gateLit` lights path 3's points green and `gateText` writes "3 · not run: another mode" in red; a
`held: "pause"` start lights its Mode and Claim points green and its Pause point red with "3 · not run: paused", its
line out grey (D-8, question 4 a); a double-click on the Claim gate runs `gate.open {start: <first row>, gate:
"claim"}` and on the Mode gate runs nothing; a press on a gate runs no select call; at 35% the gate shows its title
only (question 2 a) and a one-path lane's chip reads "Mode · Claim · Pause" while paused (L22); while paused a device's
two or more paths get `flowCentralGate:0:pause:<device>` after their Claim gate, and a device's one path draws
`flowGate:<start>/pause` in its own column and no `flowGatePause` chip (D-8). Fails on T2: no `FlowCentralGate`,
`flow_cull.js` draws nothing from `central`.

### 6.5 GATES-E2E (`test/behaviour/test_flow_central_gates.py`; the program in test mode, a temporary home, `test.paths`)

The profile: in Default, seven bindings of the test stick (Buttons 1-7; Button 7's ends only at an Xbox pad) and one
of a second test device (its Button 1); a mode Combat with no parent (Inherits from: none) and no bindings, so while
Combat is current no Default binding runs (16 S73: nothing is inherited). Drawn order: the stick's paths 1-7, then the
second device's path 8.

1. The editor opened through its way in. The window read finds `flowCentralGate:0:mode:` with `flowCentralTitle`
   "Mode: Default", `flowCentralState` "active" and `flowCentralCount` "8 paths" (each read on its own: the top is
   three lines); numbers 1-8 down both sides; one Claim gate drawn once for the stick (`flowCentralGate:0:claim:<stick>`)
   with points 1-6 and no `flowCentralPoint:<s7>:claim:left`; the second device's path 8 with its own
   `flowGate:<s8>/claim`.
2. `run.start`, `input.simulate` of the stick's Button 3: path 3's words stay empty and no reason shows.
3. `modes.switch {mode: "Combat", wait: true}`: the Mode gate's `flowCentralState` reads "not active", the count "8
   paths"; Button 3 again: `flowCentralWords:<s3>:mode` reads "3 · not run: another mode".
4. `modes.switch {mode: "Default", wait: true}`, `run.pause`: `flowCentralGate:0:pause:<stick>` after the stick's Claim
   gate, its state "paused", points 1-7; the second device's path with its own `flowGate:<s8>/pause`; a press of Button
   3 puts "3 · not run: paused" in `flowCentralWords:<s3>:pause`.
5. `run.resume`: no Pause gate.
6. `flowEditor.gate.open` with the stick's Claim gate's first path opens the stick's Module Setup (the gesture is the
   QML test's).
7. Carry-through: `profile.save` writes no gate or number (the saved file equals the one saved before the editor
   opened), `profile.diff` against it is empty, and History has no entry from opening, pausing, switching modes or
   hovering (16 S72, S97).

Fails on T2: no `flowCentralGate` objects. The calls used all exist (`modes.switch`, `data_calls.rs:702`; `run.*`,
`input.simulate`, `live_calls.rs:168-211`).

### 6.6 Tests that pin today's drawing and must change

| Test | Owner | Line (T2) | Today | Becomes |
|---|---|---|---|---|
| `core/binding_summary/tests_paths.rs` `the_claim_gate_says_claimed_or_not_claimed_and_is_left_out_for_xbox` | GATES-TEXT | 396, 403 | `assert!(!claimed.pause)`, `assert!(gate("s7", true).pause)` | `claimed.pause.is_none()`; `gate("s7", true).pause.map(\|p\| p.text) == Some("paused")` |
| `ui/binding_pages/control_layout/hover.rs` (the picture's test) | merge-only, GATES-TEXT's report | 156 | `assert_eq!(one["gates"]["pause"], json!(false))` | `assert!(one["gates"]["pause"].is_null(), "{one}")` (the key is left out while not paused) |
| `ui/flow_editor_window/tests.rs` `the_gates_follow_a_mode_switch_and_pause_during_a_run` | merge-only, GATES-CHART's report | 1073, 1084 | `["gates"]["pause"] == false / true` | `["gates"]["pause"]` is Null / `{"text": "paused", "state": "not active"}` |
| `ui/flow_editor_window/lights/tests.rs` `a_binding_stopped_at_a_box_lights_its_gates_and_only_the_box_is_red` | merge-only, GATES-CHART's report | 574-583 | "No box ran: the reason is on the gate, and nothing else lights"; `{"start": "s1", "gate": "mode", "text": "not run: paused"}` | `"gate": "pause"`; under question 4 a the start is in `boxes` with `"held": "pause"` and the comment says the path lights up to the gate that held it |
| `test/qml/gremlin_style/tst_flow_lane_words.qml` | GATES-QML | 146; 284, 293, 349, 385, 617, 625, 660, 754; 604-613, 724 | `b.gates.pause = !!paused`; the Pause chip `flowGatePause` / `flowGatePauseText` in the live-words band; "not run: paused" given to the Mode gate and drawn after the chip | `b.gates.pause = paused ? {text: "paused", state: "not active"} : undefined` and a one-path `pause` gate place; the chip's names become the Pause gate's (`flowGate:<start>/pause`) in its own column, so `test_the_gate_words_and_the_pause_gate_keep_to_the_band` and `test_long_mode_gate_words_keep_clear_of_the_pause_gate` check the Pause gate's own note in the band; the record gives "not run: paused" to `"gate": "pause"` (:724) |
| `core/flow_layout/tests.rs` `boxes_go_left_to_right_by_depth_from_the_control` | — | 157-174 | one binding, its gates | unchanged (a one-path lane keeps its gates; `lay_out` is unchanged): a guard |
| `test/qml/gremlin_style/tst_flow_canvas.qml`, `tst_flow_canvas_view.qml` | — | fixtures | per-path gates | unchanged (5.2) |

Guards that must keep passing: `app/tests/action_guard.rs`, `test_flow_editor_ids.py` (no new id), `test_file_sizes.py`,
`test_program_map_covers_files.py` (GATES-SPEC adds the new files), `test_spec_line.py`, `test_temporary_code.py`,
`test_naming_rule.py`, `test_checkbox_words.py`.

---

## 7. Spec text for the later spec agent (brief item 9)

Added text goes after a statement's existing tags, as page 16 does it (S107's 05:47 sentence); a changed sentence is
rewritten in place and its old words go in "(was: …)". Each "(was: …)" holds the statement's sentence as it stands on
`spec/stage2-answers` (spec pass 4, `397810cfd`, read 10:06). Draft words are marked *(draft)*; the words table gets
them as a short list (L17). Every added piece carries its own tag, then `(not built yet: BINDING-FLOW stage 2, gates
drawn once)`. The tags:

- **[U n]** = `[changed 2026-12-24, user: 'lets try that. approves as recommendedd' (09:26, question n a),
  D-BINDING-FLOW-CENTRAL-GATES]`: the user's answers decide it.
- **[L n]** = `[changed 2026-12-24, lead's call Ln of the central gates contract (overnight authority; the user may
  overturn it), D-BINDING-FLOW-CENTRAL-GATES]`: the lead decided it.
- **[Q n]** = `[changed 2026-12-24, user: <the answer> (question n of the central gates contract),
  D-BINDING-FLOW-CENTRAL-GATES]`: written to the recommended a); written only once the user answers.

**16 S70** (added after its tags):

> When two or more paths of one lane pass a gate, the gate should be drawn once for them, as one box in that gate's
> column: one Mode gate for the lane's paths, and one Claim gate for each device that has two or more paths with a
> Claim gate. A gate that only one path passes is drawn on that path as before. A lane's paths should be drawn grouped
> by device. [U 1, 5] The devices come in the order of their first binding in the profile, and each device's paths in
> the profile's order. [L 1] (was: no sentence on paths that pass the same gate)

**16 S71** (added after its tags):

> On a Claim gate drawn once for several paths (S70), a path that ends only at an Xbox pad has no point: its number is
> left out there, and its line goes round the gate, under it when the path's row is below the gate's middle, else over
> it. [L 5] (was: no sentence on a Claim gate drawn once; no line may pass through it, answer 1 of 09:26)

**16 S72** (added after its tags):

> A gate drawn once for several paths (S70) is read-only, drawn dashed and never saved in the same way. Nothing is
> drawn inside it: each of its paths comes in at its own numbered point *(draft: "point")* on the left side and leaves
> from the point with the same number on the right side, so the lines show which control reaches which boxes. Its top
> says what most of its paths have, and a path that differs carries its own words beside its number ("4 · not
> active"); the gate doesn't split by state. A Claim gate drawn once is for one device, and double-clicking it opens
> Module Setup for that device. [U 1, 2, 3, 5] A path's number is its place in the lane, 1 at the top, the same on
> every gate of the lane; it is drawn only, never saved, and changes when paths are added, removed, reordered or
> filtered. The top's three lines are the gate's title, its state and the number of its paths that have that state
> ("Mode: Default", "active (inherited by Combat)", "5 paths" *(draft: "N paths")*); when no state has most paths, the
> top path's state is shown. [L 2, 6, 7] Pointing at a path's control box, at one of its points or at its lines
> should light that path in the selection colour and show where it goes ("T.16000M · Button 3 → Send OSC (through
> Mode: Default and Claim)" *(draft)*). [L 12] (was: no sentence on a gate drawn once)

**16 S73** (added after its tags):

> On a Mode gate drawn once for several paths (S70), these words stand beside a path's number when they differ from
> the gate's top ("4 · not active"), and the top says what most of its paths have (S72). [U 3] (was: no sentence on a
> Mode gate drawn once)

**16 S75** (added after its tags):

> While paused, the Pause gate of two or more paths should be drawn once, like the other gates (S70, S72), after the
> Claim gate. [U 4] There is one for each device's two or more paths, as for the Claim gate, also for two or more
> paths of a device that end only at an Xbox pad. [L 9] The Pause gate stands in a column of its own after Claim, also
> on a path of its own; while paused the boxes after the gates are drawn one column further right, and nothing saved
> moves. [Q 1] The Pause gate should say **paused** *(draft)*, and on a path that leads to a box that keeps running
> while paused, **runs while paused** *(draft)*. [L 17] (was: no sentence on the Pause gate of several paths, its
> column or its words; the Stage 1 program draws it as a small chip under the last gate)

**16 S95** (one sentence rewritten):

> The status bar's mode and the Mode gates (16 S70), also a Mode gate drawn once for several paths with its top and its
> paths' words (S72), should follow the current mode as it changes; a mode switch changes only the gates' words and
> states, never their places or the paths' numbers. [L 19] (was: "The status bar's mode and the Mode gates (16 S70)
> should follow the current mode as it changes.")

**16 S99** (one clause rewritten, one sentence added after its tags):

> … first the control, then its gates (a gate that two or more paths of the lane pass is drawn once for them, in that
> gate's column, S70; the lane's paths grouped by device), then each step by its depth from the control, … [U 1, 5]
> While the profile is paused, the boxes after the gates are drawn one column further right for the Pause gates (S75);
> their saved places don't change, and Tidy lays out as when not paused. [Q 1] (was: "first the control, then its
> gates, then each step by its depth from the control")

**16 S102** (one clause rewritten; with EDIT-SPEC's sentence, E-10, in the same statement):

> … a path's two gates should shrink to one dashed "Mode · Claim" chip, a gate drawn once for several paths (S70)
> should keep its place and size and show only its title ("Mode", "Claim", "Pause") and its points, without numbers or
> path words, and a lane's inherited bindings stay one dashed chip; … [Q 2] While paused, a path's own Pause gate joins
> its chip ("Mode · Claim · Pause"). [L 22] (was: "a path's two gates should shrink to one dashed "Mode · Claim" chip,
> and a lane's inherited bindings stay one dashed chip")

**16 S107** (added after its tags):

> On a gate drawn once for several paths (S70) only the lit path's own points, number and lines should light; the
> gate's outline, its top and the other paths stay as they are. [U 4] A binding that didn't run should light its
> control and its gates up to the gate that held it, which gives the reason (S109); what comes after that gate stays
> grey. [Q 4] (was: no sentence on a gate drawn once; the Stage 1 program lights nothing of a binding that didn't run
> but its gate's reason)

**16 S109** (the clause after the first semicolon rewritten; one sentence added):

> … where a binding didn't run at all, the reason is on the gate that held it: "not run: paused" on its Pause gate, any
> other reason ("not run: another mode") on its Mode gate. [L 13] On a gate drawn once for several paths (S70) the
> reason stands beside that path's number [U 4], which turns red ("3 · not run: paused") [L 8], and the gate's outline stays as it
> is. [L 8] (was: "where a binding didn't run at all, the reason is on its Mode or Claim gate ("not run: another mode",
> "not run: paused")")

**16 S121** (one clause rewritten):

> Hovering a control row should show a small picture of that binding's chart with its Mode and Claim gates drawn on its
> path, as a path of its own (one binding is one path, so no gate is drawn once there, S70), … [U 1] (was: "a small
> picture of that binding's chart with its Mode and Claim gates drawn")

**Section 12, a new decision after D-BINDING-FLOW-SPEC-PASS-3:**

> **D-BINDING-FLOW-CENTRAL-GATES (2026-12-24)** (user, 09:26: "lets try that. approves as recommendedd", the five
> questions of `E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-questions-0926-central-gate-box.md`, each a); asked
> for at about 09:15: "i was thinking all paths would go to one central box and they would be a single box and no line
> passing though it. can you draw that?"; pictures `claude/plans/2026-12-24-edit-on-screen-mockups/` README-D.md, D-6
> chosen). The user's answers: a gate that two or more paths of a lane pass is drawn once, as one central box (the
> user's word) with a numbered point for each path on each side and nothing inside (1 a); it keeps the gates' dashed
> outline (2 a); its top says what most paths have and a differing path carries its own words (3 a); a path's lights
> and "not run" reason are on its own points and lines, and while paused a Pause gate drawn the same way follows the
> Claim gate (4 a); one Mode gate per lane, one Claim gate per device, the paths grouped by device (5 a). The lead's
> calls (contract section 10, each tagged as such): the device order (L1), the numbers (L2), the count and the tie (L6,
> L7), an Xbox-only path round the Claim gate (L5), one Pause gate per device (L9), the reason's gate (L13), the hover
> colour and path tooltip (L12), the Pause gate's words (L17), a mode switch moves nothing (L19), the paused chip (L22).
> The contract's questions 1-4 (the Pause column, the zoomed-out look, the points' place, lighting up to the holding
> gate) carry their own tags. The lead's pictures with every answer applied: `proposal-D-7-central-box-all-answers.png`,
> `proposal-D-8-central-box-paused-live.png`. 16 S70-S73, S75, S95, S99, S107, S109 and S121 changed (S102 with
> question 2). Rejected: D-5 (the lines converge and which control reaches which box shows only on hover), D-3 (a band
> through the box for each path), today's gate on every path. Stage 2, on its own side branch, merged after Stage 1 is
> installed and checked. Easy to reverse: drop the gather step; every path then draws its own gates as before.

**Also for GATES-SPEC:** glossary row 295 gains "a gate drawn once for several paths (16 S70, S72): numbered points
on both sides; its top: title, state, "N paths"; a differing path "<n> · <words>"; the Pause gate's **paused** /
**runs while paused**" *(draft)*, with "port" and "shared gate" in its "not" column (row 284 already rejects port;
"shared" is row 152's mark). "central box" is the user's own word and is **not** put in the "not" column: the words
table lists it as a draft term beside "a gate drawn once for several paths" (L17). Page 16 section 2 (the new files),
section 3 (a row: the gates drawn once, worked out with each chart, never saved), section 4 (the Claim gate's
double-click covers a gate drawn once), section 10 (a gap row: not built, Stage 2), section 11 (the tests of section
6), the README counts; Help (`qml/help/binding_flow_editor.js`): one paragraph, draft: "When several paths in a mode
pass the same gate, the gate is drawn once. Each path meets it at its own numbered point and leaves from the point with
the same number. Point at a control to see its path."

---

## 8. Writers (brief item 7)

| Agent | Files | Job | Why parallel / why one |
|---|---|---|---|
| GATES-SPEC (Sonnet) | spec page 16 (S70-S73, S75, S95, S99, S102, S107, S109, S121, sections 2-4, 10-12, README counts), glossary row 295, `qml/help/binding_flow_editor.js` | section 7's text, once the user has answered section 12 | docs only; first (change control), and after EDIT-SPEC: the same three files, one writer at a time |
| GATES-LAYOUT (Opus) | `core/flow_layout/central.rs`, `tests_central.rs`, `lanes.rs` | 3.1: which paths pass a gate once, places, numbers, the device order, the Pause column and its drawn shift, the column overlap rule | own files; the place rules and the drawn-versus-saved shift are new design |
| GATES-TEXT (Sonnet) | `core/binding_summary/central.rs`, `tests_central.rs`, `gates.rs`, `tests_paths.rs` (pin); merge-only lines for `binding_summary.rs` and `hover.rs`'s pin in its report | 3.2: the top, the count, a differing path's words, the Pause gate's words, the holding gate | own files; the words and the majority rule are fixed here |
| GATES-CHART (Opus) | `ui/flow_editor_window/central_json.rs`, `tests_central.rs`; merge-only lines for `chart.rs`, `flow_editor_window.rs`, `lights.rs` and the pins of `tests.rs` and `lights/tests.rs` in its report | 3.3: chart_json, tooltips, the real-path tests, the check of every drawn-to-saved place while paused | own files; codes to 3.1 and 3.2 as declared (Stage 1's pairing rule: written at once, merged together) |
| GATES-QML (Sonnet) | `qml/FlowCentralGate.qml`, `qml/flow_central.js`, `qml/FlowGate.qml`, `qml/flow_cull.js`, `test/qml/gremlin_style/tst_flow_central_gates.qml`, `tst_flow_lane_words.qml` (pins); merge-only lines for `FlowLane.qml`, `FlowCanvas.qml`, `flow_drag.js`, `flow_lights.js`, `FlowBox.qml` in its report | 3.4: drawing, pieces, hits, hover, zoom-out, the one-path Pause gate, the lit-up-to rule's QML side | own files; codes to 3.3's JSON |
| GATES-E2E (Sonnet) | `test/behaviour/test_flow_central_gates.py` | 6.5: the real program, live words, a mode switch, pause, Module Setup, carry-through (Save, diff, History) | test-only, beside the writers |

**Effort** (quoted from `claude/timings.md`, naming the kind):
- GATES-SPEC 3-12 min: "Sonnet non-cargo fixes and docs 1-4 min" (Planning and build chains row) for each of three
  files (page 16, the glossary, Help).
- GATES-LAYOUT 10-16 min and GATES-CHART 10-16 min: "Opus new shared owner or feature: 10-16 min" (rules of thumb).
- GATES-TEXT 5-15 min and GATES-QML 5-15 min, GATES-QML at the top of it: "Sonnet contract work" (Stage 1 wave 0 row,
  2026-12-23: 5-15 min Sonnet).
- GATES-E2E 2-10 min: "test with a clear contract" (2026-12-23 rows: took 2-10 min).
- The five code writers as one wave: "a wave 50-85 min" (Planning and build chains row), which covers the writing, the
  check of each item at about 2 times its write time on the wall and the applies.
- Then the lead's merge of the merge-only lines (~4 min, "Merge of N branches, lead"), the compile check (~4 min, plus
  5-20 min per compile or test fix, same row), the release build (warm folder: 4-5 min, the 2026-12-24 trial builds 6
  and 7) and the full run with lint (8-10 min, rules of thumb).
- **End to end:** 3-12 + 50-85 + 4 + 4 + 4-5 + 8-10 = **about 73-120 min**, plus 5-20 min per compile or test fix. If
  the build and the full run are shared with EDIT's batch, about 12-15 min of that is shared.

**Left out:** a separate carry-through agent (nothing is saved, so Library, Export, Restore, History and the Device
Pack carry nothing new; GATES-E2E checks Save, diff and History); a separate hover agent (`FlowCanvas.qml` is
merge-only and the hover rules sit in `flow_central.js`, GATES-QML's); an agent for the 500-binding view fixture
(`tst_flow_canvas_view.qml` may have another owner: 5.2); a separate pins agent (each pin sits with the writer whose
change makes it fail). Six agents, inside the 20-agent cap with no heavy build running.

---

## 9. Merge order

| Step | What | Why |
|---|---|---|
| 0 | The user answers section 12; GATES-SPEC's spec commit after EDIT-SPEC's (EDIT step 0), docs only | change control: the spec first; the same files |
| 1 | GATES-LAYOUT, GATES-TEXT, GATES-CHART, GATES-QML, GATES-E2E written at once and merged together, after EDIT's step 1 (its one batch) is merged | they code against each other's declared shapes; this group's merge-only lines go on EDIT's lines in `chart.rs` (`size_json`), `flow_layout.rs`, `FlowBox.qml`, `FlowLane.qml` and `FlowCanvas.qml` |
| 2 | The lead's merge-only lines (4.3), as EDIT's step 4 ("after step 1": `core/flow_layout.rs`, `chart.rs`, `FlowBox.qml` after EDIT's; the rest as listed), then the compile check (clippy and fmt) | EDIT's step 3 (How it flows to `box_lines`; `box_line`, `lone_box_line`, `settings_line`, `curve_words` deleted; TMP-1254 closed) touches no line of this group, so it may come before or after this step, but before the one batch build |
| 3 | The batch build, the full run and the picture compare against D-6, D-7 and D-8 at the user's size | memory: picture compare before install |

All of it is Stage 2, on its own side branch, merged only after Stage 1 is installed and checked.

---

## 10. The lead's calls (small details; each can be overturned)

- **L1** Device order: the devices in the order of their first binding in the profile's order; inside a device the
  profile's order. Applied in every lane, also where no gate is drawn once. (Answer 5 says only "grouped by device".)
- **L2** Numbers count the lane's drawn paths from the top and are the same on every gate of the lane; a gate that some
  paths don't pass shows gaps.
- **L3** A gate drawn once is `BOX.w` wide in today's gate columns; 20 units between points; the Mode gate's points
  centred on its paths' out points, never above its first path's band; a later gate's points at the same paths'
  heights on the gate before (D-7, D-8); the gates of one column (drawn once or a path's own) kept 8 apart in the order
  of their first path, inside the lane.
- **L4** Moved control boxes: the gates stand one column after the rightmost control box of their paths (gates follow
  the control, as today); the numbers keep the lane's order, whatever the boxes' heights.
- **L5** An Xbox-only path has no point on a Claim gate (16 S71; memory: Xbox output has no claims, no claim labels);
  its line goes round the Claim gate, under it when the path's row is below the gate's middle, else over it.
- **L6** A tie in the top's state: the top path's state; the count is the number with that state.
- **L7** Top: three lines, the title, the state and the count (D-7); the count is the number of paths that have the
  top's state (D-7's "5 paths" on a gate of six); the gate's tooltip has the whole top.
- **L8** A differing path's words replace its left number ("4 · not active"), elided, whole in the tooltip; a live
  reason takes the same place, in red, while lit (D-8).
- **L9** Pause gates are grouped by device like Claim gates and follow them (D-8; answer 4's "after the Claim box"),
  not one per lane; two or more Xbox-only paths of a device get one Pause gate drawn once.
- **L10** Pieces 1-2 are drawn lines: a click selects nothing; each connection keeps its own stretch from the last
  gate, which selects, lights, shows its step time, axis value and order number.
- **L11** A press, click or right-click on a gate drawn once or a point does nothing; no keyboard focus; the Claim
  gate's double-click runs `flowEditor.gate.open` with its first path (no new id or argument).
- **L12** Hover lights one path in the selection colour (accent) from its control box, its points or its pieces, with
  Rust's tooltip; the gate away from a path shows its whole top. (README-D listed the colour "to check with the user";
  it was not among the 09:26 questions.)
- **L13** "not run: paused" on the Pause gate, every other reason on the Mode gate, in a one-path lane too (16 S109
  new text; today's code puts every reason on the Mode gate; D-8 draws it on the Pause gate). Whether the path lights
  up to that gate is question 4.
- **L14** Press to find (16 S105): the outline stays one rectangle round the control box, its band's boxes and its
  points; it may cross a gate drawn once.
- **L15** `Gates.pause` becomes `Option<GateText>`; the binding pages' hover picture reads it as before.
- **L16** A one-path lane's Pause gate moves from under the last gate into its own column after Claim (with question
  1 a: 16 S75's "after Claim").
- **L17** Words, all drafts for the words table: "N paths", "paused", "runs while paused", the tooltip's form, the
  numbered "point" on a gate, and the box's name in the spec and Help: the lead's "a gate drawn once for several paths"
  or the user's own **"central box"** ("one central box", 09:15), which the words table picks between. "port", "Mode
  box" and "shared gate" are avoided (glossary rows 284, 295, 152).
- **L18** The brief's "at each row's height" is read as question 3: D-6, which the user chose, puts the points 20
  apart, not at the rows' heights.
- **L19** A mode switch (16 S95) changes only the gates' words and states, never a place or a path's number.
- **L20** A Pause point of an Xbox-only path sits at the height of its Mode point (it has no Claim point).
- **L21** The note band under a row (LIVEFIX-4) stays for a path's own gates; a gate drawn once keeps its words inside
  the box, beside the point.
- **L22** Below 60% while paused, a one-path lane's Pause gate joins its folded chip: "Mode · Claim · Pause" ("Mode ·
  Pause" for an Xbox-only path), across the three columns.

---

## 11. Risks

1. **The drawn shift while paused** (2.9): every place that turns a drawn place into a saved one must go through
   `Laid::saved_place` or the box `origin`. `edits.rs:684-685` does; Align / Distribute read `laid.places`
   (`edits.rs:789-797`) and save through `save_drawn` (:800-808); `select.area` (`flow_editor_window.rs:698-707`)
   compares drawn places with a drawn rectangle. The 6.3 test `while_paused_select_area_and_align_use_the_drawn_places`
   drives both and fails on today's code. Top risk; question 1 b) removes it.
2. **Shared files with EDIT** (5.1): `chart.rs` is merge-only for both; `size_json` holds a line of each, EDIT's
   first; `FlowCanvas.qml`'s `onPositionChanged` holds both groups' lines. The lead merges this group's lines at EDIT's
   step 4.
3. **Long lanes** (16 S104): a D-6 gate of 40 paths is about 870 units tall (72 + 20 × 40); question 3.
4. **The live words' place**: a path's words and its reason share one line inside a 160-unit box and are elided; the
   tooltip carries the whole words. The picture compare checks that "4 · not active" reads at 100%.
5. **Fixtures that no longer match Rust** (5.2): the QML canvas tests keep passing on hand-made per-path gates; the
   new QML test uses a fixture copied from a Rust answer, so the two can't drift unseen.
6. **D-7 and D-8 are the lead's pictures, not yet the user's**: this contract follows them (the top's three lines, the
   count, straight lines between gates, Pause per device, the Pause column, the lit-up-to reading); questions 1 and 4
   ask the user about the two that change what the Stage 1 program does.
7. **A second gate moved down** (2.3): with many devices of two paths each at a lane's foot, a gate could reach past
   the last row; GATES-LAYOUT clamps it and pins the case (6.1), so the lane's height (EDIT-CORE's `arrange.rs`) never
   depends on the gates.

---

## 12. Questions that need the user

Overall recommendation: **a for every question.** The contract is written to the a answers; each says what changes
otherwise. All four are about the central box (D-6) you approved at 09:26: in the Binding Flow Editor, one dashed box
that several paths of a mode pass through, with a numbered point for each path on each side and nothing drawn inside.

**1. Where should the Pause central box stand while the profile is paused?**

  Your answer 4 of 09:26 adds a Pause central box (D-6) after the Claim box while the profile is paused. Today the
  chart has two gate columns between the controls and their first boxes (Mode, then Claim), and the Pause gate is a
  small dashed chip drawn under the last gate, so nothing moves when you pause. A Pause box after Claim needs a third
  column. Example: six Default paths of T.16000M and one of Test Stick; you press your Pause and Resume button; the
  chart should then show Mode: Default, Claim, Pause, then the boxes. Picture D-8 draws a).

  - a) (recommended) While paused, every lane gets a third gate column: the Pause box stands after the Claim box (one
    for a device's two or more paths; a device's single path gets its own Pause gate in the same column), and every
    action box is drawn one column further right; on Resume they move back. Nothing saved moves: a box moved while
    paused keeps the place it would have unpaused. Why: the chart looks exactly as today whenever the profile isn't
    paused, and Pause sits in the path's order, as 16 S75 says ("after Claim"). Effort: included in this contract's
    writers (GATES-LAYOUT and GATES-CHART, timings.md "Opus new shared owner or feature: 10-16 min" each); it carries
    the top risk (every move, align or select while paused must take the shift off), which a test drives.

  - b) Always keep three gate columns, the third empty unless paused. Nothing ever moves, and that risk goes away, but
    every chart is one column (200 units) wider and every line crosses an empty column. Effort: less; no timing data
    for a saving, rough guess 1-4 min less writing.

  - c) While paused, Mode, Claim and Pause share today's two columns, each box narrower (about 112 units wide instead
    of 160); long mode and device names are cut short with "…" and shown whole on hover. Effort: no timing data yet;
    rough guess 5-10 min more (GATES-LAYOUT, GATES-QML).

**2. How should the central box look when the chart is zoomed out below 60%?**

  When you zoom out below 60%, 16 S102 shrinks each box to a chip with its title and each path's two gates to one
  dashed "Mode · Claim" chip; it says nothing about the central box (D-6). At 35% the small numbers beside the central
  box's points can't be read. Example: Default with six paths at 35%: today each path shows its own small "Mode ·
  Claim" chip.

  - a) (recommended) Each central box keeps its place and size and shows only its title ("Mode", "Claim", "Pause");
    its points stay, without numbers or path words; a one-path lane's gates still fold into "Mode · Claim" as today.
    Why: the lines still meet the same box at every zoom, so nothing jumps, and it is the same rule as a box shrinking
    to its title. 16 S102 gains one clause. Effort: included (GATES-QML, timings.md "Sonnet contract work 5-15 min",
    the Stage 1 wave 0 row).

  - b) A lane's central boxes fold into one dashed "Mode · Claim" chip across both columns, like a path's two gates.
    Fewer shapes, but with two devices the chip covers both Claim boxes, and a path with its own Claim gate can end up
    under it. Effort: no timing data yet; rough guess 5-10 min more (GATES-LAYOUT, GATES-QML).

**3. Where should each path's numbered points sit on the central box?**

  Picture D-6, which you chose, draws each central box about two rows tall, centred on its six paths, with the points
  20 units apart, so each path's line bends in to its point. The brief for this contract said "at each row's height",
  which differs once a lane has many paths: with 40 paths a D-6 box is about 870 units tall and centred on them, so
  when you scroll the lane to its first paths (a tall lane scrolls on its own, 16 S104), their lines run down out of
  view to the box. Example: Default with 40 bindings, the lane showing paths 1-8.

  - a) (recommended) As D-6 (and D-7, D-8): points 20 units apart, the box centred on its paths, the lines bending in.
    Why: it is the picture you approved, and it reads clearly as one box the paths go into and come out of; the cost
    shows only in long lanes, where pointing at a control still lights its whole path and names where it goes.
    Effort: included.

  - b) Each point at its own path's height: the box is as tall as its paths' rows and each line runs straight in and
    out. Lines stay short in a long lane; the box is a tall dashed box with a point at each row, like picture D-3
    without its bands (D-3 drew a band through the box for each path; under your answer 1 no line passes through).
    Effort: about the same (one place rule in GATES-LAYOUT, inside its 10-16 min, timings.md "Opus new shared owner
    or feature").

  - c) As D-6, but the box follows the lane's scroll so it stays beside the paths in view (it is drawn only, so it can
    move). Lines stay short, but the box moves while you scroll. Effort: no timing data yet; rough guess 10-15 min
    more (GATES-LAYOUT, GATES-QML).

**4. A press on a binding that didn't run: should its path light up to the central box that held it?**

  Today, when a press reaches a binding that doesn't run (another mode is current, or the profile is paused), the
  chart lights nothing of that path: only its gate turns red with "not run: another mode" or "not run: paused" (the
  Stage 1 program and its test say "nothing else lights"). Picture D-8 draws it differently: you press Button 3 while
  paused, and the path is green from Button 3 through points 3 of the Mode and Claim central boxes (D-6), then "3 · not
  run: paused" in red at the Pause central box, and the line out to Send OSC stays grey. This reads your answer 4 ("a
  row's lights run along its own lines and port") for a press that stops at a gate.

  - a) (recommended) As D-8: the control and its gates light green up to the gate that held the binding, that gate's
    point is red with the reason, and everything after it stays grey; the same for a path's own gates in a one-path
    lane. Why: you can see that the press arrived and exactly which rule held it, and the chart and Trace still say the
    same words (16 S109). The cost: the control box lights green although its binding didn't run, so a press lights
    the control green in every lane whose mode isn't current, up to its red point, and green could read as "ran" (16
    S107: green is what the event took); the red point and its words right after it say it didn't. Example: Button 3
    bound in Default and in Combat, Combat current and not inheriting: Default's Button 3 lights green up to "3 · not
    run: another mode". 16 S107 gains one sentence. Effort: about 6 Rust lines in `lights.rs` and 2-4 in
    `flow_lights.js`, written in GATES-CHART's and GATES-QML's reports with two tests inside their estimates, then the
    lead's merge of them: about 1-4 min (timings.md rules of thumb, "Rust fixes without cargo: 1-4 min").

  - b) As today: a binding that didn't run lights nothing; only its gate (or its point on a central box) is red with
    the reason. Effort: none.

  - c) As a), but the control box stays grey: only the path's points and lines up to the holding gate light green, so
    a green control box still always means its binding ran. Effort: about the same as a) (one condition less in
    `boxState`; the same lines and tests, about 1-4 min for the lead's merge, timings.md "Rust fixes without cargo").
