# Stage 2 contract DRAFT: editing each box's values right on the chart (Binding Flow Editor)

Writer EDIT-CONTRACT (Claude Opus 5.5) for the lead, 2026-12-24, written 08:57-09:17 Central; round 2 by
EDIT-CONTRACT-2 (Claude Opus 5.5), 09:25-09:40, from the check CHECK-EDIT-CONTRACT (09:17-09:24) and the lead's six
rulings; round 3 by EDIT-CONTRACT-3 (Claude Opus 5.5), 09:47-10:03, from the check CHECK-EDIT-CONTRACT-2 (09:40-09:45)
and the lead's seven rulings. Read-only: no program code was changed and nothing was committed. **Nothing here is
approved to build.** It turns the user's approved direction into owners, files, shapes, ids and tests; every real gap
the answers and the spec leave is a numbered question in section 9, each with a recommended a). Where the answers are
silent on a small detail, the smallest reading is taken and listed in section 3.10, so the user can overturn each.

## Round 3 (2026-12-24, what changed)

The lead's rulings (lead calls under the overnight authority), written in as decided:
1. **The "used" rule's one owner is built in this batch, by EDIT-CORE** (1.2, 2, 6.2). G-CORE is a Stage 3 group, held
   for the user's Stage 2 check and not written (its brief: `Z:/projects/program-plugins/review/s3-brief-G2-CORE.md`),
   so this batch can't wait for it. EDIT-CORE (a box writer, core) does contract G's health.rs move now
   (`Z:/projects/program-plugins/findings/s2-contract-G-logic-checker.md` :68-69, 3.1 :163-173): Health's `used_twice`
   moves to `core/health/used_twice.rs` and becomes the one public owner of the rule, in contract G 3.1's shape
   (`UsedTwice`, `used_twice_groups`, `counted_by_hint`; Health's `used_twice` made from the groups), plus
   `outputs_in_use(rows)` for the list. The vJoy list reads it; G-CORE builds on it in Stage 3 instead of moving it.
   **Contract G drops** (for the box, 6.2): G-CORE's commit 1 (the pure move), the Used twice part of commit 2
   (`UsedTwice`, `used_twice_groups`, `counted_by_hint`, Health from the groups, the Health golden's G-Q1 b rows) and
   their tests in its 5.1 (`used_twice::tests`); G1 merges only G-FORMAT. O1 is closed.
2. **D-OWNERS v2 is final** (6.1): the box bundle `s2-d-owners-core-v2`, head `0b1649e7b`, merged on
   `s2/core-stack-v2` `16572bf54` (`10d71148e`). 6.1 uses its names exactly, read from the code: `OutsideState` (pub,
   `to_json` / `from_json`), `LogicalDeviceRows::replace_unsaved`, `OscDevice::replace_input_unsaved`,
   `replace_target_unsaved`, `targets_unsaved() -> Option<Vec<Doc>>`; `edit_shared` answers `OutsideState`; targets
   keyed by id. O4 is closed.
3. **Naming controls** (3.6, 6.2, should-fix 4): the user's approved words win. The quick list's grey note and its
   tooltip say "<device> · <control>" ("Test Stick · Button 3"), as answer 5, 16 S327 and picture C-5b say. Hint 3
   (Stage 3) names controls its own way (`Names::input_label`, "Button 3", contract G :234); the difference is recorded
   in 6.2.
4. **TMP-1254** (2.2, 2.3, should-fix 5, O3): free on this worktree's tracker, on `s2/b-libpanel` (highest 1253), on
   `s2/c-ui` (highest 1252), on `s2/core-stack-v2` and on the 40 newest branches (checked in round 3 with `git grep`). EDIT-QML writes the `FlowBox.qml` comment
   and the tracker row in `claude/plans/rust-port-temporary-code.md`, in the same commit.
5. **The control box is covered** (E10, 3.11, O2): the user's direction is that every box put into the editor can be
   edited directly. Its values (Treat as, which asks the 05 S46 question; the virtual button settings; the Note) are
   added to EDIT-VALUES' readers and writes, EDIT-RULES' rules and EDIT-QML's drawing, with tests. Cost in 11.
6. **The gates** (1.3, 6.4): the gates, and the central gate boxes that replace shared gates (the central gates
   contract, `claude/plans/2026-12-24-binding-flow-central-gates-contract.md`), are not boxes: nothing in them is
   edited in place; a double-click on a Claim gate or a central Claim box opens Module Setup (16 S72). That contract
   exists: 6.4 lists each file both contracts touch, and whose it is.
7. **Where each writer writes** (2, 12): the box writes EDIT-DECL, EDIT-CORE (with the health.rs move) and EDIT-SHARED's
   core part, on `s2/core-stack-v2` `16572bf54`; the PC writes EDIT-VALUES, EDIT-RULES, EDIT-QML, EDIT-E2E and
   EDIT-SHARED's ui and app parts. EDIT-SPEC goes first, on `spec/stage2-answers`. Section 12 holds the box writers'
   briefs, ready to copy to `Z:/projects/program-plugins/review/edit-on-chart-contract.md`.

The check's six should-fixes, each closed: 1 question 1 a) names S328's last sentence as the spec change it makes
(section 9); 2 question 4 quotes answer 2 and says what D-Q10 a covers, and "the insert rule" is used in one meaning
only (section 9); 3 6.1 is the D-OWNERS v2 seam (ruling 2); 4 control names (ruling 3); 5 the TMP marker (ruling 4);
6 the several-box window opens its drafts at `boxes_edit` and OK writes into them (2.3, 3.9, 5.4). The nits: Send
OSC's "Input value" is a smallest reading (3.10 o); the wave's wall time is timings.md's current "a wave 50-85 min"
(11); the check's time and question 3 b)'s tests have figures (11, question 3); EDIT-QML's effort is quoted from
measured QML-sized writers (11); question 3 a) quotes S83 and S324 each with its own words; answer 5's quote ends
"as today" (below); spec pass 4 (`397810cfd`) is cited (it changes S324's tags and S328's Touches only); O2 is decided
(ruling 5). Also found: G-CORE's open point 2 (a Macro's joystick step) is already answered by the user (Q8 a of the
07:45 list, `Z:/projects/program-plugins/notes/decisions.md:130`: it counts in neither Used twice nor hint 3), so
EDIT-CORE builds `counted_by_hint` as contract G 3.1 writes it, with no open point.

In the body, "round 3 ruling N" names the list above; a bare "ruling N" names round 2's list below.

**After CHECK-EDIT-CONTRACT-3 (the lead, 10:15):** its three should-fixes are applied: points don't move with a taller box (2.2 `flow_hit.js` row, 5.5); the QML test lives in `test/qml/gremlin_style/` (2.1, 5.5); Health's Help sentence `qml/help/tools.js:810` is EDIT-SPEC's (section 11). Its nits wait for the batch's docs pass (user's rule, 2026-12-24 10:15).

## Round 2 (2026-12-24, what changed; kept as the record: its ruling 2 and O1-O4 are replaced by round 3)

The lead's rulings (lead calls under the overnight authority), written in as decided:
1. **One restore per place** (6.1): D-OWNERS' saved state becomes one general shape, each item as it should be or
   `null` when it isn't there; the `"made"` flag goes. D-OWNERS gives `targets_unsaved` and `replace_target_unsaved`.
   The box has been told. Cited from D-OWNERS' contract (`Z:/projects/program-plugins/review/s2-d-owners-contract.md`,
   1.3, 1.4, 2, 7.1).
2. **The vJoy list's "used" rule is G-CORE's Used twice rule** (3.6, 6.2): contract G found
   (`Z:/projects/program-plugins/findings/s2-contract-G-logic-checker.md` 3.1, 6, G-Q1 b). This batch waits for G-CORE's
   commits 1-2 and copies no part of the rule. The one function the list needs, `outputs_in_use`, is not in contract G:
   written as "to be confirmed against contract G" and listed open (O1).
3. **chart.rs and status.rs** (2.1, 2.3): the line building goes in a new EDIT-RULES file,
   `ui/flow_editor_window/box_lines.rs`; chart.rs and status.rs get merge-only lines only, so B, C, F and G keep their
   lines and how_it_flows.rs's `lone_box_line` import stays. `box_line`, `settings_line` and `curve_words` are not
   deleted in this batch; merge step 3 (section 7) deletes them, with `lone_box_line`, once nothing calls them.
4. **New Mode... in a Change Mode box's list** (3.4, 3.10 m): `name_taken` is checked first and a taken name is refused
   with Manage Modes' own words ("That name is taken."); the new mode is made where Manage Modes makes one (at the top,
   `add_mode`), not under Default. The insert rule (`flow_insert::MADE_MODES_GO_UNDER`) is for modes a flow brings. A
   lead call the user may overrule: question 4.
5. **Renaming a mode from a box**: settled by picture C-7 (pictures set scope): 3.10 n, rename stays in Manage Modes.
   Dropped from the questions.
6. **The several-box card question** (now question 3) quotes answer 1's own words and says plainly that a) departs from
   them, and why.

The check's should-fix items, each closed (the final report lists how): 1 question 3 quotes answer 1 (ruling 6);
2 the mode rename is 3.10 n (ruling 5); 3 answer 3's sentence is in section 10 and EDIT-SPEC's list (E9); 4 New Mode...
rules (ruling 4); 5 the OSC address check's owner is EDIT-VALUES in ui (3.7); 6 chart.rs and status.rs (ruling 3);
7 the vJoy list follows C-5b and C-5c (3.6); 8 both `FlowEditorEnv` implementations get `value_facts` (2.3). The nine
nits: 2.1, 2.2, 3.5, 3.6, 5.7 and section 9.

Also brought in line with spec pass 3 (`6ac6810b5` on spec/stage2-answers): S325's "the file that holds it shows *"
(E4, 3.7); 16 S84, S87 and 05 S194 let an in-place edit run while the settings window is open, the window's OK then
refused, so the old 3.10 h ("raise the card, no in-place editor") is replaced; 05 S26 (an open in-place edit is
cancelled when the editor closes, at Load, New or Quit: 3.10 l); 16 S83's double-click away from the values; BF-G41 and
BF-G42 are closed by EDIT-SPEC from sections 3.10, 4 and 10. One spec change is outside this contract's scope and is
open for the lead: 16 S85 now edits the control box's Treat as, virtual button settings and Note in place (O2).

**The user's words (the record, `claude/plans/2026-12-24-questions-0855-editing.md`):** "I want all boxes that are put
into the editor to be able to be edited directly. use a menu when needed for large batches maybe. but in the end, the
purpose of the editor is to edit quickly, not to be buried in menus and clicks." and "we show each item or bind on the
card, so editing it directly makes sense to me". The six answers, approved as recommended at 08:56:

1. C on every box: each box shows its main values as text; a click on a value edits it right there (Enter keeps it,
   Esc cancels, one Undo step). Edit Settings... opens today's settings card for the full form and for several
   selected boxes.
2. A shared item edited from the editor (an OSC target, a Logical Device input, a mode) follows the insert rule (D-Q10
   a): changed in memory, the profile shows *, Save writes it, one Undo step in the editor's list. (Spec S325 reads
   "the file that holds it shows *".)
3. Changing an input's kind while boxes use it is refused, naming the boxes: "Gear lever is used by 2 boxes as a
   button. Change them first, or make a new input."
4. Built as part of Stage 2, on its own side branch, after the spec is updated with these answers; it doesn't touch
   Stage 1's install and check.
5. In a box's quick list, a vJoy button another control already sends to is greyed but still choosable, with the
   tooltip "vJoy 1 Button 2 is used by Test Stick · Button 3. Two controls may overwrite each other."; picking it gives
   hint 3's mark as today.
6. A vJoy button the output module doesn't claim shows "(not claimed)" in red, is not choosable from the quick list,
   and has the tooltip "vJoy 1 Button 9 isn't claimed. Claim it in Output Module Setup first."; the full settings card
   can still pick it, "as today" (see question 1: the card can't today).

**Pictures (scope, not pixels):** `claude/plans/2026-12-24-edit-on-screen-mockups/` C-1 to C-8 (README-C.md). C-4 every
box shows its values; C-5b and C-5c the vJoy list as answers 5 and 6 redrew it (they replace C-5's list; C-5's status
bar words stand); C-6 a number; C-7 a mode with New Mode...; C-8 "Edit Settings of 3 Boxes..."; C-2 and C-3 the shared
target hint and a bad port.

**Paths.** `N` = `native/crates`; `core/`, `ui/`, `app/`, `actions/` = `N/<crate>/src/`; `qml/`, `action_plugins/`,
`test/` at the root. Two trees are cited:
- **T2** = the Stage 1 editor as installed, `E:/RustBuild/wt/pf-trial2` at `649c41ed1`, for `qml/`, `action_plugins/`
  and the `ui/` editor files.
- **CS** = the Stage 2 core stack `f8c8078d3` (`refs/remotes/box-s2stack/s2/core-stack`; A + B1 + C-CUT + D-CORE +
  D-PLAN), for `core/` and where its `ui/` lines differ from T2. CS's base is the older trial-2 commit `b17566b56`, so its
  `ui/flow_editor_window*.rs` are a few lines off T2's (edit_box T2 :850 / CS :846; box_ok :901 / :897; edit :815 /
  :811; chart.rs box_json :726 / :738, its "line" :745 / :757; the Fake env tests.rs :169 / :147). Both are given where a
  writer needs them.
- **V2** = the box's core stack v2, `s2/core-stack-v2` at `16572bf54` (`refs/remotes/box-s2v2/s2/core-stack-v2`:
  fix-store, fix-cut, fix-d, E-CORE, D-OWNERS core, and D-OWNERS' core v2 `0b1649e7b` merged at `10d71148e`), the
  writers' base (round 3 ruling 7). It adds `flow_insert::MADE_MODES_GO_UNDER` (`789e9bfdf`) and 6.1's names; its `health.rs`
  is T2's (1119 lines, `used_twice` :911, `compute` :1031, `pub mod loops;` :1101).
- The spec: `spec/stage2-answers` at spec pass 4 (`397810cfd`; pass 3 `6ac6810b5` holds the answers, pass 4 changes
  S324's tags and S328's Touches only).

---

## 1. Scope

### 1.1 What this group builds

| Ref | What | Spec (spec pass 3 `6ac6810b5` has the answers; EDIT-SPEC adds what this contract settles) |
|---|---|---|
| E1 | Every action box shows its main values as text lines (1 to 3) under its title, at zoom 60% and above (C-4) | 16 S324, S67 (the settings line becomes the value lines), S102 (chips still title only) |
| E2 | A click on a value opens an in-place editor on it: a list, a number (arrow-key nudge), or a text field (C-5b, C-6, C-2); Enter keeps, Esc cancels; one Undo step per change | 16 S83, S84, S86, S87, S89, S324; 05 S24, S26, S194 |
| E3 | Values whose settings can't fit (Macro steps, Response Curve points, Send OSC's Values list, recorded keys, a file, a press-to-pick axis, Condition tests) show a summary; a click opens the settings window | 16 S127 (the forms stay) |
| E4 | Shared items edited on the box: an OSC target's address (host:port), a Logical Device input's name; New Mode... in a mode list. In memory, the file that holds it shows * (OSC's file, the Logical Device's file, the profile for a mode), Save writes, one Undo step; "used by N boxes" while editing (C-2) | 16 S325; 09 S200 |
| E5 | The vJoy output list's states: used (grey, choosable, tooltip) and not claimed (red "(not claimed)", not choosable, tooltip) (C-5b, C-5c); the "used" rule's one owner, Health's Used twice moved to `core/health/used_twice.rs` (round 3 ruling 1) | 16 S327, S328, S264; 01 S161, S275 (G-Q1 b, moved from stage 3 to stage 2 by EDIT-SPEC); glossary row 147 |
| E6 | The settings window for several selected boxes: "Edit Settings of N Boxes..." on the box menu, "(mixed)" fields, OK one Undo step (C-8; question 3) | 16 S83, S324 (the window serves several boxes); BF-G42 |
| E7 | Every in-place gesture is a declared action (control API) | 13 S174, S175 and new 13 statements (section 4); BF-G41 |
| E8 | While the profile is running: values are read-only (look, don't change) | 16 S92 |
| E9 | Changing a Logical Device input's kind while boxes use it is refused with answer 3's words | 16 S326 (written; nothing to build until a kind change exists: question 2) |
| E10 | The control box (a binding's start) shows its Treat as, virtual button settings and Note as values and edits them in place; a Treat as change that removes connections asks 05 S46's question first (round 3 ruling 5; 3.11; question 5 for the drawing) | 16 S85, S324; 05 S46 |

### 1.2 Left to other groups (seams in section 6)

- **D-OWNERS** (`Z:/projects/program-plugins/review/s2-d-owners-contract.md` 7.1, "CHANGED, the lead's seam"; built
  in V2, `0b1649e7b`): the in-memory owners (`add_unsaved`, `create_from_row`, `add_target_unsaved`, the pending
  targets list in `DeviceState`, `OutsideOwners`, `OutsideState`, the replace-in-place calls, the FlowEditor page
  restore). This group writes no file of D-OWNERS' (6.1).
- **G-CORE** (contract G, `Z:/projects/program-plugins/findings/s2-contract-G-logic-checker.md`; Stage 3, held for the
  user's Stage 2 check, not written): hint 3 and its mark (`core/hints/outputs.rs`), built in Stage 3 on EDIT-CORE's
  `core/health/used_twice.rs` (round 3 ruling 1). This group draws no mark; the rule's one owner is EDIT-CORE's (6.2).
- **D-CORE** (merged in CS): the made-modes record of a step (`make_modes_for_insert`, `insert_made_modes`). New Mode...
  uses the same record through one helper (3.4, 2.3).
- **D-EDIT**: the insert's sequence and its FlowEditor page restore registration. This group registers the same
  restore (6.1).
- **B, C, F, G**: their lines in the shared editor files (`flow_editor_window.rs`, `flow_editor_model.rs`, `chart.rs`,
  `status.rs`, `FlowCanvas.qml`, `FlowCanvasMenu.qml`, `WindowBindingFlowEditor.qml`) and B's How it flows
  (`how_it_flows.rs`). This group's lines there are merge-only (2.3).

### 1.3 Not built here

- "New Target..." in the Send OSC target list and "New input..." in the Logical Device list (README-C's cost line
  names them as extra work; the answers ask only for New Mode..., C-7). Targets are made in OSC Module Setup, inputs on
  the Logical Device page, as today.
- Renaming a mode from a box (3.10 n).
- The gates, and the central gate boxes that replace shared gates (the central gates contract,
  `claude/plans/2026-12-24-binding-flow-central-gates-contract.md`), are not boxes: nothing in them is edited in place;
  a double-click on a Claim gate or a central Claim box opens Module Setup (16 S72). F2 and Tab never stop on them
  (that contract's 2.8).
- Hint 3 and its mark (G-CORE and G-UI, Stage 3).

---

## 2. Owners and files

Eight writers, one owner per file. Size rules: program files under 1,500 lines, tests under 2,000, split by subject;
every report gives before and after line counts. Words: the glossary. Every commit has `Spec: <page> <S refs>` and the
Co-Authored-By line. PC writers do not build or run cargo (batch build, CLAUDE.md 5); box writers check as main runs
them (core under Wine, as D-OWNERS did; section 12).

| Writer | Model | Where (round 3 ruling 7) | Owns | Like Stage 1 |
|---|---|---|---|---|
| **EDIT-SPEC** | Sonnet | PC, first, on `spec/stage2-answers` | spec pages 16, 05, 13, 01 (S275's tag for the Used twice split), glossary rows, Help, map fragment | MAP / HELP |
| **EDIT-DECL** | Sonnet | box, on V2 | `core/action_registry.rs` (the `BoxValue` declaration), the 27 kinds' own files in `actions/src/` | REG |
| **EDIT-CORE** | Opus | box, on V2 | the per-box height in `core/flow_layout.rs`; the claimed-id cut in `core/output_devices.rs`; new `core/usages/shared_items.rs`; new `core/profile_model/box_mode.rs`; **the Used twice move and split**: `core/health.rs`, new `core/health/used_twice.rs`, `core/health/testdata/expected.json` (round 3 ruling 1) | LAYOUT |
| **EDIT-SHARED** | Opus | core part on the box (V2); ui and app parts on the PC | new `core/flow_insert/shared_edit.rs` (box); new `ui/backends/flow_shared.rs`, new `app/flow_editor_host/shared_world.rs` (PC) | D-OWNERS |
| **EDIT-VALUES** | Opus | PC | new `ui/action_editor_backend/box_values.rs` and `box_values/` (each kind's reader, choices, checks and write over the families; the control box's values, `box_values/control.rs`) | FORMS-A |
| **EDIT-RULES** | Opus | PC | new `ui/flow_editor_window/values.rs`, `boxes_card.rs`, `box_lines.rs`, `control_values.rs` (and their tests) | EDBACK |
| **EDIT-QML** | Sonnet | PC | `qml/FlowBox.qml`, new `FlowValueEditor.qml`, `FlowValueList.qml`, `FlowBoxesSettings.qml`, `flow_values.js`, `flow_value_actions.js`, `treat_as.js`; `qml/flow_hit.js`; the `treatAs` words of `qml/InputBehavior.qml` (a pure move); TMP-1254's row in `claude/plans/rust-port-temporary-code.md` (round 3 ruling 4) | EDFRAME slice |
| **EDIT-E2E** | Sonnet | PC | `test/behaviour/test_flow_edit_in_place.py`, `test/unit/test_flow_value_ids.py`, `test/unit/test_flow_value_steps.py` | PINS / E2E |

### 2.1 New files

| File | Owner | Holds | Planned size |
|---|---|---|---|
| `ui/action_editor_backend/box_values.rs` | EDIT-VALUES | module doc; `ShownValue`, `ValuePart`, `Choice`, `ChoiceState`, `ValueFacts`; `lines_of(action, facts, own)` (draw time, from the element); `check_shared(item, key, text, facts)` (3.7); `RustEditorBackend::{value_choices, check_value, set_value}` (on a draft editor); the dispatch by tag | ~280 |
| `ui/action_editor_backend/box_values/table.rs` | EDIT-VALUES | the table-driven kinds: read through `fields::read` (`fields.rs:422`), write through `simple_write` (`base_calls.rs:272`), lists from the form's own choices; Change Mode's target writes the field `target_modes` (`fields.rs:143`, its setter's count check :555-571) | ~220 |
| `ui/action_editor_backend/box_values/outputs.rs` | EDIT-VALUES | Map to vJoy (device, output; the three states, 3.6), Map to Xbox (`pad_choices` :182, `target_choices` :146, `set_target` :169), Map to Mouse | ~260 |
| `ui/action_editor_backend/box_values/osc.rs` | EDIT-VALUES | Send OSC: target list (the form's `choices`, `ui/action_editors/send_osc.rs:159`), the target's address (shared; checked by Module Setup's own `check_target`, 3.7), Address, Min, Max; Values summary (card); writes through `SendOscCalls::write` (`ui/action_editor_backend/send_osc.rs:258`) | ~220 |
| `ui/action_editor_backend/box_values/logical.rs` | EDIT-VALUES | Map to Logical Device: the input list (`picker_state`, `map_to_logical_device.rs:83`; `set_identifier` :174) and the input's name (shared) | ~150 |
| `ui/action_editor_backend/box_values/modes.rs` | EDIT-VALUES | Change Mode's type and mode list with New Mode...; Condition's all/any | ~150 |
| `ui/action_editor_backend/box_values/control.rs` | EDIT-VALUES | the control box's values (3.11): `control_values()` (its declared list, beside the kinds' `box_values`), `control_lines(input, binding)`, `control_choices(..)`, `control_write(..) -> ControlEdits` over the virtual button's own rules (`ui/profile_qml/buttons.rs` `VirtualButton` :92-260, `hat_directions` :52, `set_hat_state` :72) | ~200 |
| `ui/action_editor_backend/box_values/tests/{mod,table,outputs,osc,logical,modes,control,guard}.rs` | EDIT-VALUES | 5.3 | ~250 each, guard ~120 |
| `ui/flow_editor_window/control_values.rs` | EDIT-RULES | the in-place rules of the control box (3.11): `control_set` as one step through `box_ok_control`'s calls, the 05 S46 refusal without `confirm`, "its own window is open" | ~180 |
| `ui/flow_editor_window/tests_control_values.rs` | EDIT-RULES | 5.4's control rows | ~300 |
| `core/health/used_twice.rs` (+ `core/health/used_twice/tests.rs`) | EDIT-CORE | contract G 3.1 (round 3 ruling 1): `UsedTwice { mode, target, shown, rows }`, `pub fn used_twice_groups(rows) -> Vec<UsedTwice>`, `pub fn outputs_in_use(rows) -> Vec<UsedTwice>`, `pub fn counted_by_hint(target) -> bool`, `pub(super) fn used_twice(rows) -> Hits` (Health's, from the groups, sentences unchanged) | ~170 / ~280 |
| `qml/treat_as.js` | EDIT-QML | `question(kind, n, inPlace)`: the 05 S46 question's fields for `Confirm.ask`, moved from `InputBehavior.qml:37-48` (one owner of the words; 3.11) | ~30 |
| `ui/flow_editor_window/values.rs` | EDIT-RULES | the in-place rules on the editor: `ValueEdit` (the open editor), `value_edit`, `value_choices`, `value_check`, `value_set`, `value_cancel`; the one-value draft step; the shared path; New Mode...'s refusals; the R7 order; `editing_words(box, label)` for the status bar | ~440 |
| `ui/flow_editor_window/boxes_card.rs` | EDIT-RULES | the several-box window (under question 3 a): `boxes_edit`, `boxes_set`, `boxes_ok`, `(mixed)`; one step over N drafts; `selected_words(n, kind)` for the status bar | ~300 |
| `ui/flow_editor_window/box_lines.rs` | EDIT-RULES | a box's chart JSON lines and height (3.5): `box_lines_json(facts, value_facts, action, own, used_by) -> (Value, i32)` over `box_values::lines_of`, and `control_lines_json(input, binding) -> (Value, i32)` over `box_values::control_lines` (3.11); the one place chart_json's `"lines"` and `"h"` are made (ruling 3) | ~150 |
| `ui/flow_editor_window/tests_values.rs`, `tests_boxes_card.rs`, `tests_box_lines.rs` | EDIT-RULES | 5.4 | ~700, ~400, ~200 |
| `core/usages/shared_items.rs` (+ `tests.rs`) | EDIT-CORE | `SharedRef`, `BoxUse`, `boxes_using(profile, facts, item)`: the boxes that use an OSC target, a Logical Device input or a mode, by `iter_usages` (`core/usages.rs:356`) | ~140 / ~220 |
| `core/profile_model/box_mode.rs` (+ tests in `profile_model/tests_box_mode.rs`) | EDIT-CORE | `impl ProfileModel { pub fn make_mode_for_box(&mut self, name: &str) -> Result<(), Refusal> }` (3.4): `add_mode` at the top, recorded as a made mode of the step through D-CORE's one helper | ~50 / ~150 |
| `core/flow_insert/shared_edit.rs` (+ `tests/shared_edit.rs`) | EDIT-SHARED | `SharedEdit`, `impl OutsideOwners { pub fn edit_shared(..) }` (an impl block beside D-OWNERS' `outside.rs`; `OutsideOwners`' fields `logical`, `osc`, `turns` are `pub`, D-OWNERS 1.4) and the state it records (3.7, 6.1) | ~180 / ~300 |
| `ui/backends/flow_shared.rs` | EDIT-SHARED | `SharedItemsWorld` (3.8), `install`, `uninstall`, `installed` (the `backends/flow_editor.rs:135-150` pattern) | ~70 |
| `app/flow_editor_host/shared_world.rs` (+ `tests.rs`) | EDIT-SHARED | `AppSharedWorld` over `ProgramOwners.logical` / `.osc` and the `OutsideOwners` D-OWNERS' `insert_world.rs` builds | ~90 / ~200 |
| `qml/FlowValueEditor.qml` | EDIT-QML | the in-place number and text field at screen scale over the value (C-6, C-2, C-3), the note card under it ("used by", the error), Enter, Esc, focus loss, Tab | ~260 |
| `qml/FlowValueList.qml` | EDIT-QML | the in-place list (C-5b, C-5c, C-7): ticked row, grey and dimmed-with-red rows with tooltips (3.6), New Mode... with its name field and its refusal, type-to-find for long lists | ~260 |
| `qml/FlowBoxesSettings.qml` | EDIT-QML | the several-box window (question 3 a): its fields from the declared values, "(mixed)", Label and Activate rows, Cancel and OK; floats like `FlowBoxSettings.qml` | ~260 |
| `qml/flow_values.js` | EDIT-QML | where each value part sits on a box (for the hover marks, the click and the editor's place) | ~90 |
| `qml/flow_value_actions.js` | EDIT-QML | the declared ids of 4 (B's `flow_library_actions.js` pattern), `list(w)` | ~170 |
| `test/qml/gremlin_style/tst_flow_value_editor.qml` | EDIT-QML | 5.5 (run by `test/qml/test_qml_pieces.py`, which reads only `test/qml/*/tst_*.qml`) | ~250 |
| `test/behaviour/test_flow_edit_in_place.py` | EDIT-E2E | 5.6 | ~450 |
| `test/unit/test_flow_value_ids.py`, `test_flow_value_steps.py` | EDIT-E2E | 5.7 | ~150, ~140 |

### 2.2 Existing files changed (owned)

| File (lines) | Owner | Seam | Change |
|---|---|---|---|
| `core/action_registry.rs` (261, T2) | EDIT-DECL | `ActionDeclaration` :59-91; `modes` :87-90 is the precedent (a field not in `to_json` :97-120) | `pub box_values: &'static [BoxValue]` and the types of 3.1; not part of `to_json` (so `actions.types` and its golden table are unchanged); the golden table in `action_registry/tests.rs` gains the field |
| `actions/src/<kind>.rs` x 27 | EDIT-DECL | each kind's `ActionDeclaration {` (e.g. `send_osc.rs:205`, `map_to_vjoy.rs:471`, `tempo.rs:445`, `wait.rs:456`, `change_mode.rs:194`, `map_to_logical_device.rs:369`) | `box_values: &[...]` as section 3.2's table; numbers carry the form's own step, range and decimals |
| `core/flow_layout.rs` (270, CS) | EDIT-CORE | `BOX` :150 (160 x 56), `ROW` :159 (80), `LayoutInput` :58-71, `lay_out` :174, `tidy` | `LayoutInput.heights: &HashMap<BoxId, i32>` (a box missing from it is `BOX.h`); a band's row step is its tallest box plus the gap (`ROW - BOX.h`), so C-4's rows move down; the way in stays at `BOX.h / 2` from the top (README-C: "Their connector stays at the top line"); `places_of`, saved places and `tidy` unchanged in rule |
| `core/output_devices.rs` (606, T2) | EDIT-CORE | `dest_modules` :198-226 (the claim cut to the driver's ids; `available` :207-215), `update_choices_from` :281-309 | the cut becomes one function, `pub fn claimed_ids(claim: &Claim, driver: Option<&DriverIds>, kind: Kind) -> BTreeSet<u32>`, which `dest_modules` calls (a pure move, its own commit) and the quick list calls (3.6). When the driver doesn't list the device (`available` false: `None`, or no ids of any kind), the module's own claim stands uncut, exactly as `dest_modules` keeps it today |
| `qml/FlowBox.qml` (230) | EDIT-QML | `line` :42 (`node.box.line`), `width`/`height` :55-56 (from `layout.box`), `flowBoxLine` :115-125, the way in :128-134 | height from `node.h`; up to three value lines from `node.box.lines` (values in `Style.fgSoft`-like light text #D4D4D8, joining words in the note grey `Style.fgMuted`, C-4); a dotted underline on each editable part while the pointer is over the box and the profile is stopped; a red part for "can't send" (`cant_send`); the way in at `layout.box.h / 2`; chips unchanged (title only). The control box: today's line (`ownLine` or the "axis as button" label, S85) stays on its first line and its value lines follow (3.11), so a control box with no values (a button with no Note: every control box of C-4) is drawn as today. Until merge step 3 the Library's boxes still draw `node.box.line`: that read carries `// TEMP (TMP-1254): removed at merge step 3 (How it flows to box_lines)`, and EDIT-QML writes TMP-1254's tracker row in the same commit (round 3 ruling 4; the row below) |
| `claude/plans/rust-port-temporary-code.md` | EDIT-QML | the tracker's open entries | TMP-1254's row, in EDIT-QML's commit with the `FlowBox.qml` comment: "TMP-1254: the Library's How it flows still gives one `line` per box through `lone_box_line` / `box_line` / `settings_line` / `curve_words` (chart.rs) and `FlowBox.qml` still reads `node.box.line`; files `ui/flow_editor_window/chart.rs`, `qml/FlowBox.qml`; goes at merge step 3 (section 7); open". `test_temporary_code.py` passes on EDIT-QML's branch (the comment has digits, `_GOOD` :50, and its row, :174) and on the merge (chart.rs's comment is the lead's merge-only line, 2.3, with the same number) |
| `qml/InputBehavior.qml` (Stage 1, CONTROLBOX's; no other Stage 2 owner found) | EDIT-QML | `treatAs` :27-49 | a pure move, `Spec: none (no behaviour change)`: the `Confirm.ask` fields come from `TreatAs.question(kind, n, false)` (`qml/treat_as.js`), the same words, so the window and the box ask one question (05 S46) |
| `core/health.rs` (1119, V2) | EDIT-CORE | `fn used_twice` :911-955 (private), `compute` :1031 (call :1034), `pub mod loops;` :1101 | round 3 ruling 1, two commits as contract G 2 gives them (:68): **commit 1**, a pure move of `used_twice` to `core/health/used_twice.rs`, `mod used_twice;` beside `pub mod loops;`, `Spec: none (no behaviour change)`, every `core/health/tests.rs` test unchanged; **commit 2**, contract G 3.1's split (G-Q1 b: only vJoy, Xbox and Logical Device outputs are counted; keys, mouse buttons and motion, OSC and a Macro's joystick step are not, Q8 a), `Spec: 01 S161, S275; 16 S264`, the commit saying it changes built behaviour (Health's Used twice no longer tags those). health.rs ends ~1075 lines |
| `core/health/testdata/expected.json` | EDIT-CORE | the Health golden | commit 2 only: the `usedTwice` rows of keys, mouse, OSC and a Macro's joystick step go; every other row and count as before (contract G 5.1's changed golden) |
| `qml/flow_hit.js` (CS lines) | EDIT-QML | `outPoints` :28, `inPoint` :49-51, `nodeAt` :60-63 (all from `layout.box.h`) | `nodeAt` uses a node's own `h` (`node.h || layout.box.h`). **Points do NOT move with a taller box** (round 3 check should-fix 1): a start's (control box's) out point stays at `layout.box.h / 2`, every in point stays at `layout.box.h / 2`, and an action box's out points keep today's spread over `layout.box.h` (not `node.h`), so lines, the gates contract's centring (its 2.3) and saved places never shift when a box grows lines; the pin is a QML test in 5.5 (`a_taller_box_keeps_its_points`), not 5.4's chart JSON, which holds only point names; `valueAt(node, px, py)` from `flow_values.js` |
| family files of `ui/action_editor_backend/` | EDIT-VALUES | `send_osc.rs` `read_data` :148 (private); `map_to_xbox.rs`, `map_to_logical_device.rs` | visibility only (`pub(super)` / `pub(crate)`), no rule moves; each a one-line change in the report. `osc_server_window::check_target` (:126-153) is already `pub` in the ui crate: called as is |

### 2.3 Merge-only lines (the lead; each file has another Stage 2 owner)

| File | Lines |
|---|---|
| `ui/flow_editor_window.rs` (1173 T2, 1150 CS) | `mod values; mod boxes_card; mod box_lines; mod control_values;` and the tests mods (beside :15-24); `Dialog::Boxes { boxes: Vec<(String, DraftId)>, kind: String, answer: String, profile: u64 }` (beside `Dialog` :90-113) with its arms in `mode()`, `name()`, `answer()`, `profile()`: its drafts are opened by `boxes_edit` (one per box, 3.9) and held until OK or Cancel; `close_dialog` (:970-989) discards every draft of `Dialog::Boxes`; `FlowEditor` gains `value_edit: Option<values::ValueEdit>` (:178-199); `on_notice` (:1001) cancels an open value editor as Esc does when its box goes or another profile opens, and the editor's close does the same (05 S26); the status parts get `values::editing_words` / `boxes_card::selected_words`. Size: +~45 lines, stays under 1,500 |
| `ui/flow_editor_window/chart.rs` (841 T2 / 853 CS) | in `box_json` (CS :738-790): `"line": box_line(..)` (:757) becomes `"lines"` and `"h"` from `box_lines::box_lines_json(..)`; `size_json` (:558) and the layout input (`"layout"` :526) take each box's `h`. Nothing else: `box_line` (:199-221), `lone_box_line` (:224-233), `settings_line` (:248-279) and `curve_words` (:281-292) stay for How it flows until merge step 3, and `lone_box_line` carries `// TEMP (TMP-1254): removed at merge step 3 (How it flows to box_lines)` (its tracker row is EDIT-QML's, 2.2); `control_json` (:603-624) also writes the control box's `"lines"` and `"h"` from `box_lines::control_lines_json(..)` (3.11). The central gates contract's ~15 lines in this file are merged after these (6.4) |
| `ui/flow_editor_window/status.rs` (105 T2) | in `status_json` (:81-100): while an in-place editor is open, `"editing"` is the words `values::editing_words` gives ("Editing: <box> · <value> (Enter keeps it, Esc cancels; one Undo step)", C-5) instead of :95-96's "Editing: <action> (OK is one Undo step)"; with 2+ boxes selected, `"selected"` from `boxes_card::selected_words` ("Selected: 3 boxes (Send OSC)", C-8). The words are made in EDIT-RULES' files; status.rs only places them |
| `ui/flow_editor_window/chart/tests.rs` (CS :142), `ui/flow_editor_window/tests.rs` (CS :933) | the two reads of `"line"` read the box's joined `"lines"` text instead (the editor's boxes have no `"line"` after this batch) |
| `ui/flow_editor_window/tests.rs` (`impl FlowEditorEnv for Fake`, T2 :169 / CS :147) | `value_facts: Mutex<ValueFacts>` on the Fake and `fn value_facts(&self) -> ValueFacts { .. clone() }`, so EDIT-RULES' tests set the facts they need (the check's should-fix 8) |
| `ui/backends/flow_editor.rs` (`FlowEditorEnv` :21-48) | `fn value_facts(&self) -> box_values::ValueFacts` (asked before the lock, R7), a required method with no default body (a default would let a side forget it); its body in `app/flow_editor_host/env.rs` (`impl FlowEditorEnv for ProgramFlowEnv`, :136), one body |
| `ui/flow_editor_model.rs` (733 T2) | invokables beside `edit_box` :163-174: `value_edit(box, value) -> QString`, `value_choices(box, value) -> QString`, `value_set(box, value, to) -> QString`, `value_cancel() -> QString`, `value_check(box, value, text) -> QString`, `boxes_edit(boxes_json) -> QString`, `boxes_set(value, to) -> QString`; a `value_editing` property (bool, NOTIFY `changed`); bodies one line each through `step` (:328-339) |
| `qml/WindowBindingFlowEditor.qml` (492) | `import "flow_value_actions.js" as FlowValueActions` and `.concat(FlowValueActions.list(_win))` where the window defines its actions (B and G add theirs the same way); one `FlowValueEditor {}`, one `FlowValueList {}` and one `FlowBoxesSettings {}` beside `_boxDialog`; `undoWhy`/`redoWhy` (CS :186-195) also give `Style.closeSettingsToUndo` / `ToRedo` while a value editor is open (3.10 f) |
| `qml/FlowCanvas.qml` (676) | in `Keys.onPressed` (:460-470): F2 runs `box.value.edit {box}` on the one selected box; a left press on a value part (`Hit.valueAt`) while stopped runs `box.value.edit {box, value}` after the select; a double-click away from the values opens the settings window (16 S83); the overlay's place follows scroll and zoom (the editor sits in screen pixels, not in `_world`'s scale) |
| `qml/FlowCanvasMenu.qml` (123) | in the box menu (:72-89): with 2+ boxes selected, "Edit Settings of N Boxes..." first (`flowEditor.boxes.edit`, actionId), else today's "Edit Settings..." |
| `qml/FlowLane.qml` | the `FlowBox` delegate (:113-127) passes `editable: !_lane.canvas.editor.running` and the open value (`_lane.canvas.valueOpen`) |
| `core/profile_model/flow_insert.rs` (D-CORE's, CS :84-120) | a pure move, `Spec: none (no behaviour change)`: the two records of a made mode (the push :104-109 and its parent :113-115) become one helper, `pub(super) fn note_made_mode(&mut self, name: &str, parent: Option<&str>)`, which `make_modes_for_insert` and EDIT-CORE's `make_mode_for_box` both call, so the made-modes record has one owner |
| `core/profile_model/mod.rs` | `mod box_mode;` and its tests mod |
| `core/usages.rs` | `pub mod shared_items;` beside `pub(crate) mod actions;` (:15) |
| `core/flow_insert.rs` (D-CORE's) | `pub mod shared_edit;` beside D-OWNERS' `pub mod outside;`; `core/flow_insert/tests/mod.rs` `mod shared_edit;` |
| `ui/backends.rs`, `ui/lib.rs`, `ui/action_editor_backend.rs` | `pub mod flow_shared;`; `pub mod box_values;` |
| `app/flow_editor_host.rs` | `pub(crate) mod shared_world;` |
| `app/shell/program/screens.rs` | after D-OWNERS' `insert_world::install` line: `crate::flow_editor_host::shared_world::install(&library.owners, &outside);` |
| `N/app/tests/data/action_ids.txt` | the ids of section 4, regenerated with `write_action_ids` |
| `test/unit/test_flow_editor_ids.py` | `_declared` reads `qml/flow_*actions.js` (B's change); the ids of 4 move from `STAGE2_IDS` to declared |
| `core/health.rs` | none: EDIT-CORE owns it in this batch (2.2); G-CORE's Stage 3 lines in it build on EDIT-CORE's (6.2) |

---

## 3. Data shapes

### 3.1 The declaration (`core/action_registry.rs`, EDIT-DECL)

```rust
/// One value a box shows as text and edits in place (16 S67, S324; the user's answer 1, 2026-12-24). Declared in the
/// kind's own file, beside its other facts, so no list of kinds is kept anywhere else (chart.rs:234-235's gap).
#[derive(Clone, Copy, Debug)]
pub struct BoxValue {
    /// Its id in chart_json and the control API: "target", "address", "max", "output".
    pub key: &'static str,
    /// The field's words in the kind's form ("Max", "Address"): the status bar, the step name, the window.
    pub label: &'static str,
    /// The box's text line it sits on, 1 to 3, in this order on the line.
    pub line: u8,
    pub editor: ValueEditor,
    /// A shared item's value: a change changes every box that uses the item (answer 2, S325).
    pub shared: Option<SharedItem>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ValueEditor {
    /// A list of the form's own choices (C-5b, C-7).
    List,
    /// A number field: arrow keys change it by `step` (C-6), Page Up and Page Down by 10 steps; kept inside
    /// `min..=max`; shown with `decimals` after the point, `scale` times the stored value, then `unit`
    /// (Tempo stores seconds and shows "250 ms": scale 1000, unit " ms"). All the form's own numbers.
    Number { step: f64, min: f64, max: f64, decimals: u8, scale: f64, unit: &'static str },
    /// A one-line text field (C-2).
    Text,
    /// Shown as a summary only; a click opens the settings window (E3).
    Card,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedItem { OscTarget, LogicalInput, Mode }
```

### 3.2 What each kind shows and how each value is edited (EDIT-DECL declares; EDIT-VALUES reads and writes)

Every number's step, range and decimals are the form's own (`action_plugins/<dir>/<Name>Action.qml`); the ones read
for this draft are cited, EDIT-DECL reads the rest and `test_flow_value_steps.py` pins each against its form (5.7). A
value that doesn't apply now (Wait's count when it doesn't repeat by count, Map to Mouse's button in Motion) isn't
shown; the reader decides (3.4). Lines are joined with " · " in the note grey (C-4).

| Kind (tag) | Line 1 / line 2 (example) | Values: key (editor) |
|---|---|---|
| Axis Delta (`axis-delta`) | "Threshold 0.05" | `threshold` (Number, step 0.05, `AxisDeltaAction.qml:41`) |
| Axis Sensitivity (`axis-sensitivity`) | "S-curve · 40" | `shape` (List), `curvature` (Number -100 to 100, step 1, `AxisSensitivityAction.qml:105-107`) |
| Chain (`chain`) | "3 steps · 1.0 s" | `steps` (Number 1 to 99, `ChainAction.qml:102-103`; fewer asks first, 3.10 g), `timeout` (Number, step 0.1, :84) |
| Change Mode (`change-mode`) | "Switch to Combat" (C-4, C-7) | `change_type` (List: Switch, Cycle, Previous, Unwind, Temporary, `actions/change_mode.rs:19-32`), `target` (List of the profile's modes and New Mode..., shared Mode; writes the field `target_modes`, `fields.rs:143`; a Cycle's several modes: Card) |
| Condition (`condition`) | "Button 5 held?" / "all of 2 tests" (today's words, `chart.rs:243-259`) | `tests` (Card), `operator` (List: all of, any of; only with 2 or more tests) |
| Description (`description`) | the text | `description` (Text) |
| Double Tap (`double-tap`) | "250 ms · press" | `threshold` (Number, step 0.05 s, `DoubleTapAction.qml:56`, shown in ms), `activate_on` (List) |
| Dual Axis Deadzone (`dual-axis-deadzone`) | "Inner 0.05 · Outer 0.95" | `inner_deadzone`, `outer_deadzone` (Number, the form's step), axes (Card: press-to-pick, 16 S130) |
| Hat as Buttons (`hat-buttons`) | "4-way" | `button_count` (List: 4-way, 8-way; fewer asks first, 16 S23) |
| Load Profile (`load-profile`) | the file's name | `profile` (Card: the form's Open box) |
| Macro (`macro`) | "3 steps" | `steps` (Card) |
| Map to Keyboard (`map-to-keyboard`) | "Ctrl+F5" | `keys` (Card: the form's recorder) |
| Map to Logical Device (`map-to-logical-device`) | "Button 1 · Gear lever" (C-4) | `input` (List: the inputs of the kind the box takes, `choice_label`, `logical_rows.rs:177`), `name` (Text, shared LogicalInput: its user label). The input's Kind: question 2 |
| Map to Mouse (`map-to-mouse`) | "Button · Left" or "Motion · 90°" | `mode` (List), `button` (List) or `direction` (Number 0 to 360, step 15, set in JS, `MapToMouseAction.qml:211-213`); speeds (Card) |
| Map to vJoy (`map-to-vjoy`) | "vJoy 1 · Button 6" (C-4) | `device` (List: the vJoy devices that have an output module), `output` (List: section 3.6's states) |
| Map to Xbox (`map-to-xbox`) | "Pad 1 · A" | `pad` (List, `pad_choices`), `target` (List, `target_choices`) |
| Merge Axis (`merge-axis`) | "Average" | `operation` (List), axes (Card) |
| Pause and Resume (`pause-resume`) | "Toggle" | `operation` (List) |
| Play Sound (`play-sound`) | "beep.wav · 80" | `file` (Card: the form's Open box), `volume` (Number 0 to 100, `PlaySoundAction.qml:143-144`) |
| Response Curve (`response-curve`) | "Cubic Spline" (today's words, `chart.rs:260-262`) | `curve_type` (List of the three, `curve::Kind::name`), points (Card) |
| Run Command (`run-command`) | "notepad.exe" / "-x" | `executable` (Text), `arguments` (Text) |
| Send OSC (`send-osc`) | "Mixer · 192.168.1.20:9000" / "/mixer/fader1" / "Input value · 0.00 – 1.00" (C-4) | `target` (List: the form's target choices), `target_address` (Text "host:port", shared OscTarget, C-2), `address` (Text), `values` (Card: "Input value"), `min`, `max` (Number -100000 to 100000, step 0.1, `SendOscAction.qml:249-251`, :269-271) |
| Smart Toggle (`smart-toggle`) | "one memory · 0.50 s" | `delay` (Number, step 0.05, `SmartToggleAction.qml:45`) |
| Split Axis (`split-axis`) | "Split at 0.00" | `split_value` (Number, step 0.05, `SplitAxisAction.qml:38`) |
| Tempo (`tempo`) | "250 ms · release" | `threshold` (Number, step 0.05 s = 50 ms, `TempoAction.qml:55`; scale 1000, unit " ms"), `activate_on` (List) |
| Text to Speech (`text-to-speech`) | the text | `text` (Text); rate, volume, pitch (Card) |
| Wait (`wait`) | "200 ms · Hold" (glossary row 284) | `wait_ms` (Number 10 to 3600000, step 10, `WaitAction.qml:83-85`), `repeat_mode` (List), `repeat_count` (Number 1 to 1000, :140-141, only when it repeats by count) |

### 3.3 The readers and writers (`ui/action_editor_backend/box_values.rs`, EDIT-VALUES)

```rust
/// One part of a box's text line: a value (a click edits it) or a joining word (grey, not clickable).
pub struct ValuePart {
    pub key: Option<&'static str>,       // None: a joining word ("Switch to", " · ")
    pub text: String,
    /// Red: the part names something that can't be sent (a vJoy output not claimed, an OSC target that is gone);
    /// the box's existing "can't send" mark (chart.rs:756-762) stays the one error mark.
    pub cant_send: bool,
}

/// What the readers ask, read once before the profile's lock (R7): the usage facts (vJoy claims and the driver's
/// ids, `Facts::vjoy_claim` / `vjoy_driver_ids`, as `chart.rs:64-72` lists them), OSC's targets as every reader sees
/// them (`OscDevice::targets_unsaved()` when Some, else the file's list: D-OWNERS 7.1, V2 `osc_device.rs:339`), the
/// Logical Device's rows, the profile's modes, and the outputs in use with the rows they were found in
/// (`health::used_twice::outputs_in_use` over `health::rows_of`, EDIT-CORE's, 6.2).
pub struct ValueFacts { /* facts, osc_targets: Vec<Doc>, logical: Vec<LogicalRow>, rows: Vec<health::Row>, in_use: Vec<UsedTwice> */ }

/// Draw time (16 S67): the box's lines, from its element only (no draft, no editor), so the chart stays cheap.
pub fn lines_of(action: &Element, facts: &ValueFacts, own: Own<'_>) -> Vec<Vec<ValuePart>>;

/// A shared value's typed text checked by its owner's own check, as it is typed (C-3's red frame) and again at
/// Enter (3.7): Ok the edit to make, Err the owner's own sentence.
pub fn check_shared(item: &SharedRef, key: &str, text: &str, facts: &ValueFacts) -> Result<SharedEdit, String>;

pub enum ChoiceState { Normal, Used, NotClaimed, New }
pub struct Choice {
    pub value: serde_json::Value,         // what box.value.set takes as `to`
    pub text: String,                     // "Button 2", "Combat", "New Mode..."
    pub note: String,                     // the small grey words after a used row: "used by Test Stick · Button 3" (C-5b); "" for none
    pub state: ChoiceState,
    pub tip: String,                      // the tooltip (3.6); "" for none
    pub ticked: bool,                     // the box's value now
}

impl RustEditorBackend {
    /// The list of a List value, the form's own choices (each family's), with their states.
    pub fn value_choices(&self, cx: &CallCx<'_>, key: &str, facts: &ValueFacts) -> Result<Vec<Choice>, EditorError>;
    /// The check a typed text of the box's own value gets as it is typed (C-3's red frame): the value, or the
    /// owner's own sentence.
    pub fn check_value(&self, cx: &CallCx<'_>, key: &str, text: &str) -> Result<serde_json::Value, String>;
    /// The change into the editor's box draft, through the kind's own write (`simple_write`, `SendOscCalls::write`,
    /// `set_identifier`, `set_target`): the same rules and checks the window uses. Nothing reaches the box until the
    /// draft is committed (05 S21).
    pub fn set_value(&self, cx: &CallCx<'_>, key: &str, value: &serde_json::Value) -> Result<(), EditorError>;
}
```

Rule: one owner per value. The words a value shows for an output ("vJoy 1 · Button 6") are the ones the row chips and
today's box line use (`binding_summary::summarize_action`, `core/dest_text.rs`), so the box, the pages and Search
never disagree; the reader splits them into parts, it doesn't make new words.

### 3.4 The in-place edit, in order (`ui/flow_editor_window/values.rs`, EDIT-RULES)

```rust
/// The one open in-place editor (one at a time).
pub struct ValueEdit { pub box_id: String, pub key: &'static str, pub editor: ValueEditor, pub shared: Option<SharedRef> }

impl FlowEditor {
    pub fn value_edit(&mut self, box_id: &str, key: &str) -> String;       // opens; "" key: the box's first value
    pub fn value_choices(&self, box_id: &str, key: &str) -> String;        // 4: choices JSON
    pub fn value_check(&self, box_id: &str, key: &str, text: &str) -> String; // "" or the sentence (C-3)
    pub fn value_set(&mut self, box_id: &str, key: &str, to: &Value) -> String; // the change: one step
    pub fn value_cancel(&mut self) -> String;                              // Esc: nothing changes
}
```

`value_set` for a value of the box itself, every step outside the profile's lock unless named:
1. Refusals that change nothing first: running ("The profile is running.", S92), no such box or value (`not_found`,
   `bad_args` listing the box's keys), a not-claimed vJoy output (its tooltip sentence, 3.6).
2. `facts = env.value_facts()` (before the lock, R7).
3. `draft = m.open_box_draft(box)` (lock; `box_drafts.rs:97-113`), `handle = backend.open_box_editor(draft)`
   (`action_editor_backend.rs:460`), `backend.set_value(cx, key, to)` (the family write takes the lock itself, as
   the window's calls do: never inside a step, R7), `backend.close_editor(handle)`.
4. One step: `self.edit(StepKind::Settings, "Edit <box name>: <label>", |m| m.commit_box_draft(draft))`
   (`flow_editor_window.rs:815-832`; `commit_box_draft` `box_drafts.rs:136-177`): its fingerprint check (16 S87), its
   point check (fewer points take their connections, 16 S23), and `Ok(false)` when nothing changed, so no step
   (05 S24). The box's new settings change the fingerprint an open settings window of the same input compares with,
   so that window's **OK** is then refused with "This input was changed while its action editor was open." (16 S84,
   S87; 05 S194: the in-place edit itself works on the box's current value and is never stale).
5. Refused at 3 or 4: `m.discard_box_draft(draft)` (:181), the sentence answered and shown in the status bar
   (`refusal`, 16 S80); nothing changed.

A shared value (`ValueEdit.shared` is Some): 3.7's path.

**New Mode...** (`to: {"new": "<name>"}`; ruling 4, a lead call the user may overrule: question 4):
1. Refusals first, in a read, nothing changed: running ("The profile is running."); `clean_mode_name(name)` empty:
   "A mode needs a name." (`add_mode`'s own words, CS `modes.rs:345`, and `modes.add`'s, `app/shell/data_calls/
   parts.rs:874`); `m.name_taken(name, "")` (CS `modes.rs:316`, capitals and spacing ignored, 04 S40): "That name is
   taken." (Manage Modes' own words, `qml/DialogManageModes.qml:93`). The list stays open with the sentence under the
   name field, as C-3's red frame.
2. The draft as steps 2-3 above, its target written as the new name (Change Mode's `target_modes` setter checks only
   the count for the type, `fields.rs:555-571`, so a name not made yet is taken).
3. One step: `record_step(FlowEditor, Settings, "New mode <name>", |m| { m.make_mode_for_box(name)?;
   m.commit_box_draft(draft) })`. `make_mode_for_box` (EDIT-CORE, `core/profile_model/box_mode.rs`) calls `add_mode`
   (CS `modes.rs:341`, "Adds a top-level mode": the place Manage Modes' New Mode makes one, `ModeEdit::Add`, T2
   `ui/profile_qml/modes.rs:145-156`), not under Default (`flow_insert::MADE_MODES_GO_UNDER` is the rule for modes a
   flow brings, 16 S196), and records it through D-CORE's helper `note_made_mode` (2.3), so Undo takes the box back and
   then the mode (CS `profile_model/flow_insert.rs:84-90`: "its Undo takes them back after the boxes and its Redo puts
   them back first"); the profile shows * (S325: "the profile for a mode"). Refused there: nothing changed (record_step
   puts back what `f` changed), the draft discarded, the sentence shown.

### 3.5 chart_json, a box (`ui/flow_editor_window/box_lines.rs`, EDIT-RULES; placed by chart.rs's merge-only line)

```
{ id, kind, name, "h": 56 | 72 | 88,            // BOX.h plus 16 per line after the first (README-C: 56 -> 88 for three lines)
  "lines": [ [ {"text": "Mixer", "key": "target"}, {"text": " · "}, {"text": "192.168.1.20:9000", "key": "target_address",
                "shared": {"item": "oscTarget", "id": "c2d7...", "name": "Mixer", "usedBy": 3}} ],
             [ {"text": "/mixer/fader1", "key": "address"} ],
             [ {"text": "Input value", "key": "values", "card": true}, {"text": " · "}, {"text": "0.00", "key": "min"},
               {"text": " – "}, {"text": "1.00", "key": "max"} ] ],
  "values": [ {"key": "target", "label": "Target", "editor": "list"},
              {"key": "min", "label": "Min", "editor": "number", "step": 0.1, "min": -100000, "max": 100000, "decimals": 2} , ... ],
  // the rest as today (chart.rs:741-775): lane, place, placed, origin, points, keeps_running_while_paused, binding, mark, shared
}
```
`"line"` goes from the editor's boxes (16 S67's settings line is now the lines). The Library's How it flows (CS
`how_it_flows.rs:104`) keeps its `"line"` from `lone_box_line` in this batch (ruling 3) and moves to
`box_lines::box_lines_json` at merge step 3 (section 7), which deletes the old line builders.

### 3.6 The vJoy output list (answers 5 and 6; pictures C-5b and C-5c; EDIT-VALUES `outputs.rs`, EDIT-CORE)

The quick list holds every id the vJoy driver gives that device for the box's kind (`Facts::vjoy_driver_ids`), in
number order; when the driver doesn't list the device, it holds the module's claimed ids (`claimed_ids` with no driver
cut, 2.2), all Normal or Used. Each row is in one state; a row that is both used and not claimed is NotClaimed (it
can't send, which matters more):

| State | When (the owner of the rule) | Drawn (C-5b, C-5c; the program's dark tokens, `qml/Style.qml`) | Choosable | Tooltip |
|---|---|---|---|---|
| Normal | claimed (`output_devices::claimed_ids`, the card's own cut, `output_devices.rs:198-226`, 05 S118) and no other control sends to it in a mode this box runs in | the menu's text; the pointer's row has the hover shade (`Style.menuHover`) | yes | none |
| Used | claimed, and another control sends to it in a mode this box runs in, inheritance counted: Health's Used twice rule, its one owner `core/health/used_twice.rs` (EDIT-CORE, round 3 ruling 1; contract G 3.1's `UsedTwice` / `counted_by_hint`, G-Q1 b: vJoy counts; 16 S263-S264; 01 S161, S275), read through `outputs_in_use` (6.2), so the grey, Health's list and, in Stage 3, hint 3's mark agree | the name in grey (`Style.fgMuted`), then small grey words "used by Test Stick · Button 3": each other control as "<device> · <control>" (round 3 ruling 3: the record's words; several joined with ", " and the last with " and ", as hint 3's note joins them, S263); the hover shade lights it | yes; picking it is one step like any other, and hint 3 (G's) then marks the box | "vJoy 1 Button 2 is used by Test Stick · Button 3. Two controls may overwrite each other." |
| NotClaimed | not in `claimed_ids` (the output module doesn't claim it) | the name dimmed (`Style.fgDisabled`), then "(not claimed)" (`core/dest_text.rs:20` `NOT_CLAIMED`, the glossary's) in red (`Style.danger`, the program's "can't send" colour, as `VJoySelector.qml:149-152`); only "(not claimed)" is red; the row doesn't light up under the pointer (C-5c) | no (a click does nothing; `box.value.set` refuses with the tooltip sentence) | "vJoy 1 Button 9 isn't claimed. Claim it in Output Module Setup first." (the button's own number) |

The box's current output keeps only its tick (no fill: the hover shade follows the pointer, README-C's first detail),
in whatever state it is in (a saved output that is no longer claimed shows ticked, dimmed and "(not claimed)" in red, as
the window shows "⚠ Button 9", `VJoySelector.qml:144-161`). Tooltips are drawn under the pointer, not 16 px above the
row as the program's tooltip style puts them (`theme/GremlinStyle/ToolTip.qml`, `y: -implicitHeight - 16`), so they
don't cover the box's value (README-C's second detail; checked at the picture compare). The device list (`device`)
lists the vJoy devices that have an output module (the window's `vjoy_devices`, `output_devices.rs:493`).

### 3.7 Shared items (answer 2, S325; EDIT-SHARED, EDIT-VALUES for the checks)

```rust
// core/flow_insert/shared_edit.rs (EDIT-SHARED). Carries values its ui caller has already checked (below).
pub enum SharedEdit {
    /// The Send OSC box's "host:port" (C-2), checked.
    OscTargetAddress { id: String, host: String, port: i64 },
    /// The Logical Device input's own name, its user label (`LogicalRows::set_user_label`, CS logical_rows.rs:710-724;
    /// its only rule: the text stripped, the system name cleared).
    LogicalName { uid: String, name: String },
}
/// The two sides of a shared edit's page part (6.1): each names only the one item edited.
pub struct SharedChange { pub before: OutsideState, pub after: OutsideState }

impl OutsideOwners {
    /// 16 S325, 09 S200, answer 2: the change in memory (`dirty()`; the file that holds it shows *: OSC's file, the
    /// Logical Device's file); nothing is saved; the next File › Save Profile writes it (D-OWNERS 1.3: `save_if_dirty`,
    /// the pending targets written with the inputs in one write). A target: the held row from
    /// `self.osc.targets_unsaved()` (else the file's list), its host and port changed, then
    /// `self.osc.replace_target_unsaved(&after)` (V2 `osc_device.rs:347`, `Result<bool, String>`; Ok(false): the
    /// target is gone or the same, answered as that, nothing changed). A name: `self.logical.edit(|r|
    /// r.set_user_label(..))` (`logical_device.rs:99`, `logical_rows.rs:759` V2: the label rule stays its owner's), the
    /// row read back with `by_uid(..).to_json()` before and after. Answers `SharedChange` in D-OWNERS' `OutsideState`
    /// (`flow_insert/outside.rs:37` V2): `before` = the item as it was, `after` = as edited (a target under
    /// `osc_targets` by id, a name under `logical` by uid). Err: nothing changed, the owner's own sentence. Tells as
    /// `make` does (D-OWNERS 1.4): a target `self.osc.say(Topic::OscServerSettingsChanged)` (`say` is `pub(crate)`,
    /// core's own); a name, the rows' own notice. `OutsideOwners::set` and `tell` stay private to `outside.rs`.
    pub fn edit_shared(&self, edit: &SharedEdit) -> Result<SharedChange, String>;
}

// core/usages/shared_items.rs (EDIT-CORE)
pub enum SharedRef { OscTarget(String), LogicalInput(String), Mode(String) }
pub struct BoxUse { pub box_id: String, pub kind: String, pub control: String /* "Test Stick · Button 3" */, pub mode: String }
/// The boxes that use the item, each once, from the one walk (`iter_usages`, usages.rs:356; `Target::OscOut`,
/// `Target::Input` of the Logical Device, `Target::Mode`, references.rs:120-137 CS). "used by N boxes" counts these.
pub fn boxes_using(profile: &Profile, facts: &dyn UsageFacts, item: &SharedRef) -> Vec<BoxUse>;
```

**The check's owner (should-fix 5).** Core has no ui dependency, so the check runs in ui, in EDIT-VALUES'
`box_values::check_shared` (`box_values/osc.rs`, `logical.rs`): "host:port" is split at its last ":" and checked by
Module Setup's own `osc_server_window::check_target(name, host, port, targets, own_id)` (T2 `ui/osc_server_window.rs:
126-153`, already `pub` in the ui crate), with the target's own name and id and `ValueFacts.osc_targets` (the pending
list first), so the box and Module Setup refuse with the same words ("Type the computer to send to.", `check_host`'s
words, PORT_WHY "Use a whole number from 1 to 65535 for the port.", :22, through `check_port` :104). A missing port
is PORT_WHY. The Logical Device name has no refusal of its own (`set_user_label` only strips it). `SharedEdit` then
carries the checked host and port; `edit_shared` checks only that the item is still there.

`value_set` of a shared value, in order: refusals first (running; the item gone: the words the box's "can't send" mark
already uses for it, EDIT-SHARED names them in its report, O5); `edit = box_values::check_shared(..)?` and `boxes =
boxes_using(..)` (before the lock); `change = world.edit_shared(&edit)?` (before the lock, as D-OWNERS' `make`);
then under the lock one step: `m.set_page_restore(StepPlace::FlowEditor, Some(world.restore()))` and
`record_step_with_page(FlowEditor, Settings, "Edit <item name>: <label>", PagePart { device: None, modes: vec![],
before: change.before.to_json(), after: change.after.to_json() }, |_| Ok(()))` (CS `undo_record.rs:789-803`: a step
with only a page part is pushed as a page step, `record` :806, `push_page_step` :828); refused there: the restore run
on `change.before.to_json()` (`OutsideOwners::restore`, V2 `outside.rs:245`), nothing left changed. Undo
puts the item back in memory (the restore), Redo changes it again; after a Save, Undo shows * again (D-OWNERS 2, "After
a save"). Inside a program-driven capture the step's FlowEditor page part is kept by D-OWNERS' 7.1 rule (Q4 b changed:
`ModelChange.outside`, `insert_outside`), so the control API journal's Undo takes the edit back too, as it does an
insert's.

While a shared value is edited, the note card under the field says "<item> is used by N boxes. Enter changes all N; Esc
cancels." (C-2; one box: "Mixer is used by 1 box (this one)." as picture A-2's words), and the same value on the other
boxes that use the item gets a faint blue highlight (C-2). The other boxes' text changes only at Enter (C-3).

### 3.8 The program side (`ui/backends/flow_shared.rs`, EDIT-SHARED)

```rust
pub trait SharedItemsWorld: Send + Sync {
    /// OutsideOwners::edit_shared over the program's one Logical Device rows and OSC rows (ProgramOwners).
    fn edit_shared(&self, edit: &SharedEdit) -> Result<SharedChange, String>;
    /// THE FlowEditor page restore: the same `OutsideOwners::page_restore()` D-OWNERS' insert world gives (D-OWNERS 1.4;
    /// one restore per place, the newest stands: undo_list.rs:306-322 CS), so an insert's step and an edit's step are
    /// put back by one function whichever registered last (6.1).
    fn restore(&self) -> PageRestore;
}
pub fn install(world: Arc<dyn SharedItemsWorld>); pub fn uninstall(); pub fn installed() -> Option<Arc<dyn SharedItemsWorld>>;
```

### 3.9 The several-box window (`ui/flow_editor_window/boxes_card.rs`, under question 3 a)

`boxes_edit(ids)`: 2 or more boxes; opens one draft per box at once (`m.open_box_draft(box)`, `box_drafts.rs:97-113`,
each with its fingerprint, as `edit_box` opens one, `edits.rs` `open_dialog`) and holds them in `Dialog::Boxes` (2.3;
the one dialog: with another open it answers that one again, as `edit_box` does, `flow_editor_window.rs:850-855`); a
draft that can't be opened refuses the whole call and discards those opened; answers `{form: "FlowBoxesSettings.qml", title: "Edit
Settings of 3 Boxes · Send OSC", boxes, fields: [{key, label, editor, value | "mixed": true, choices?}], label: {value
| mixed}, activation: {press, release | mixed} | null}`. The fields are the kind's declared values that are not Card
and not shared (a shared item is one item, edited on its box); "(mixed)" where the boxes differ (C-8). Boxes of
different kinds get Label and Activate on press / release only. `boxes_set(key, to)` changes the window's copy only.
OK (`flowEditor.box.ok`, the one dialog's OK): the window's changed fields are written into the drafts opened at
`boxes_edit` (3.4 step 3's editor handle and `set_value` on each held draft; no new draft is opened at OK), then ONE
step "Edit 3 boxes" committing every draft (`commit_box_draft` each, inside one `record_step`), so a box changed
elsewhere after `boxes_edit` fails its fingerprint check (16 S87); any refusal refuses the whole step and the profile
is as before (record_step puts back what `f` changed); the window stays open with the sentence, as a box window's
refused OK does. A "(mixed)" field nobody touched
writes nothing (each box keeps its own value). Cancel: every draft discarded.

### 3.10 Details this draft assumes (smallest readings; each can be overturned)

a. **Focus loss keeps the value** (Explorer's rename, and the window's own Label field, `FlowBoxSettings.qml:242-245`
   `onEditingFinished`); a value that fails its check closes with nothing changed and its sentence in the status bar.
b. **Lists:** a click on a row picks it (that is the Enter); arrow keys move, Enter picks, Esc closes; a list of more
   than 12 rows gets a find line at its top (typing narrows it: the vJoy list can hold 128 buttons).
c. **Numbers:** ↑ and ↓ change by the step, Page Up and Page Down by ten steps, clamped to the range; the note under it
   says "↑ ↓ to change by 0.1" (C-6); the nudges are one change, kept at Enter as one Undo step.
d. **Keyboard reach:** F2 on the selected box opens its first value; Tab keeps the open value and opens the next value
   of the same box, Shift+Tab the one before; Tab on the last value keeps it and closes. Enter on a selected box, and a
   double-click away from its values, still open the settings window (16 S83 as changed).
e. **Zoom:** values show at 60% and above (below it a box is a title chip, 16 S102); the in-place editor is drawn in
   screen pixels over the value at the program's own font size at every zoom, so it is readable at 10% and not huge
   at 400%; F2 works at every zoom.
f. **Undo while editing:** Edit › Undo and Redo are greyed while an in-place editor is open, with today's words
   ("Close the box's settings to undo.", `Style.closeSettingsToUndo`), as while the settings window is open (16 S84);
   Ctrl+Z inside a text field is the field's own.
g. **Fewer points** (Chain's steps, Hat as Buttons' 4-way): an in-place change that removes connected points asks the
   window's own question first (05 S49, 16 S23; the same `connections_lost_by`, `action_editor_backend.rs:245-259`).
h. **The settings window open on the same input** (replaces round 1's "raise the window"; 16 S84, S87, 05 S194): its
   box's values still edit in place, each its own Undo step; the change shows in the chart and in the open window at
   once, and the window's **OK** is then refused with "This input was changed while its action editor was open."
i. **Run starts while a value is open:** "Run just runs" (16 S92): the editor stays open with its text, Enter answers
   "The profile is running." and keeps it open, Esc closes it.
j. **Words from the pictures vs the program's:** where a picture's sentence differs from the program's own refusal,
   the program's own wins (C-3's "The port must be 1 to 65535." is shown as PORT_WHY, "Use a whole number from 1 to
   65535 for the port.").
k. **Hover marks:** the dotted underline shows on every editable part of the box under the pointer (C-4), never while
   the profile runs, never on Card values' joining words.
l. **An open in-place edit at close** (05 S26): when the editor closes, another profile opens (Load, New), or the
   program quits, it is cancelled as if Esc was pressed; no question.
m. **New Mode...** (ruling 4; question 4): a taken name ("combat" when Combat exists) is refused with "That name is
   taken." and an empty one with "A mode needs a name."; the mode is made at the top, as Manage Modes makes one.
n. **Renaming a mode** (ruling 5): not on the box. Picture C-7 shows the mode list with New Mode... and no rename, and
   pictures set scope; answer 2's "a mode" among the shared items, through D-Q10 (the items an insert makes in
   memory), reads as New Mode.... Renaming stays in Manage Modes with its own Undo list (16 S90, BF-G3).
o. **Send OSC's "Input value"** (the check's nit): README-C's cost line lists it among the in-place lists ("a list
   (target, Input value, ...)"), but the Values list holds one row per value sent (each with its own kind and text), so
   one in-place list can't hold it. It is a Card value: its summary ("Input value") opens the settings window. A
   one-value list of the value kinds is the larger reading, left for the user to ask for.
p. **The control box whose own settings window is open** (round 3 ruling 5): its values are not edited in place; a click on
   one brings the window to the front, as a second double-click does (16 S84). Why: that window holds its own edits
   until OK (`ControlEdits`, `box_ok_control` `flow_editor_window.rs:926-953`) and has no fingerprint check, so an
   in-place edit beside it would be overwritten by its OK. Other boxes' values still edit in place (16 S84).
q. **Control names in the vJoy list** (round 3 ruling 3): "<device> · <control>", the record's words, for every other control;
   two or more are joined with ", " and the last with " and " (S263's "Button 3 and Button 6").

### 3.11 The control box's values (round 3 ruling 5; 16 S85, 05 S46; EDIT-VALUES `box_values/control.rs`, EDIT-RULES `control_values.rs`, EDIT-QML)

The control box is not an action kind, so its values are declared in one place in EDIT-VALUES
(`box_values::control_values()`, a `&'static [BoxValue]` in 3.1's type), not in the registry. The values are the
control box settings window's own fields (`qml/FlowControlSettings.qml`, T2), each shown only when the window shows it:

| Key | Label | Shown when | Line (example) | Editor | Written through |
|---|---|---|---|---|---|
| `treat_as` | Treat as | the control has a choice (an axis or a hat; a button or key has none, `InputBehavior.qml:21-23` `hasChoice`) | "Treat as Button" ("Treat as" a joining word, the kind the value) | List: the control's own kind and Button (the window's two, `editor.behavior.treatAs.*`) | `ProfileModel::set_behavior` (`core/profile_model/flow_edit.rs:120`) |
| `between_low`, `between_high` | Activate between | an axis treated as a button | "-1.000 to -0.500 · from Anywhere" | Number -1 to 1, step 0.1, 3 decimals (`FlowControlSettings.qml:54-61`); a low above the high is clamped to it, as the slider keeps them | the virtual button's own writes (`ui/profile_qml/buttons.rs` `VirtualButton::set_lower_limit` :181, `set_upper_limit` :190) into the element, then `set_virtual_button` (`flow_edit.rs:101`) |
| `entered_from` | when entered from | as above | (the same line) | List: Anywhere, Above, Below (:75) | `VirtualButton::set_direction` :209, then `set_virtual_button` |
| `hat_directions` | Activate on | a hat treated as a button | "On North, East" | Card (the window's `HatDirectionSelector`, a several-pick) | the window |
| `note` | Note | the Note is set; an empty Note has no line and is reached by Tab after the last value, F2 on a control box with no other value, or the window | the Note's text | Text (one line) | `ProfileModel::set_note` (`flow_edit.rs:144`) |

Today's first line stays: `ownLine` ("your control", "Combat's own", picture 03) or S85's label "axis as button"; the
value lines follow it, 16 px each (the box height rule of 3.5). So every control box of C-4 (buttons, no Note) is drawn
as today. The control box's out point stays at `BOX.h / 2` from its top (its first line, as an action box's way in),
so the gates and the central gate boxes keep their places (6.4).

`value_set` on a control box (its id is its start's id, as `edit_box` takes it, `edits.rs:106`), in order:
1. Refusals first: running ("The profile is running.", S92); its own window open (3.10 p: the window is brought to
   the front, `{ran: false, reason: "The control's settings are open."}`, new words for the words table); a Treat as
   change while the start has connections, without `confirm: true`: refused with the 05 S46 question's own text
   ("Changing how this input is treated removes the 2 connections it has now.", `InputBehavior.qml:39-40`). The click
   asks that question first (`Confirm.ask` with `TreatAs.question(kind, n, true)`, 2.1) and sends `confirm: true` on
   **Change and Remove**.
2. `edits = box_values::control_write(..)` (before the lock): a `ControlEdits` (`flow_editor_window.rs:84-88`) with one
   field set.
3. One step `self.edit(StepKind::Settings, "Edit <control>: <label>", |m| ..)` with `box_ok_control`'s own calls in its
   order (Treat as, then the virtual button, then the Note, `flow_editor_window.rs:934-944`); EDIT-RULES moves that
   body into one function both call (`control_values::write_control(m, start, &edits)`, a pure move in the merge-only
   lines of `flow_editor_window.rs`, `Spec: none (no behaviour change)`). An unchanged value makes no step (each `set_*`
   answers Ok with nothing changed, 05 S24). A Treat as yes removes the connections in the same step (S85, 05 S46).

The question's in-place note: the window's note says "It is applied when you press OK, and Undo takes it back."
(`InputBehavior.qml:42`); in place there is no OK, so `question(kind, n, true)` gives "Undo takes it back." (new
words, section 10).

---

## 4. Control API calls (13-control-api.md form; window actions under key `flowEditor`, `qml/flow_value_actions.js`)

Every id is a window action declared in QML (13 S119); a click, a key and `action.run` run one function (R2). Answers:
`{ran: true}`, `{ran: true, result}`, `{ran: false, reason}`, `{error, code}`. A box is named as 13 S170 says (its id,
or a label one box has: `_withBox`, `flow_actions.js:64-69`); a value by its declared `key` (3.2). These close BF-G41
(EDIT-SPEC writes them into 13 beside S174 and adds in-place edits to S175's greyed list).

| Id | Arguments | Enabled / reason | Answer |
|---|---|---|---|
| `flowEditor.box.value.edit` | `box`, `value?` (left out: the first) | stopped ("The profile is running.", 13 S175) | opens the in-place editor on screen (the click, F2); `{ran: true, result: {value, editor: "list"/"number"/"text"/"card", text, shared?: {item, name, usedBy}}}`; a Card value opens the settings window as `flowEditor.box.edit` does; a key the box lacks is `bad_args` listing its keys |
| `flowEditor.box.value.choices` | `box`, `value` | always (looking, 13 S169) | `{ran: true, result: {choices: [{value, text, note, state: "normal"/"used"/"notClaimed"/"new", tip, ticked}]}}` (3.6); not a List value: `bad_args` |
| `flowEditor.box.value.check` | `box`, `value`, `text` | always | `{ran: true, result: {ok: true}}` or `{ran: true, result: {ok: false, reason}}` (C-3's red frame); changes nothing |
| `flowEditor.box.value.set` | `box` (a box, or a control box by its start id), `value`, `to` (the typed text, a number, a choice's `value`, or `{new: "<name>"}` for New Mode...), `confirm?` (a control box's Treat as that removes connections: 05 S46's yes, 3.11) | stopped | `{ran: true}`: one Undo step ("Edit <box>: <label>"; a shared item "Edit <item>: <label>"; "New mode <name>"); nothing changed: `{ran: true}` and no step (05 S24); a refusal `{ran: false, reason}` with the owner's sentence (a not-claimed output: its tooltip; a bad port: PORT_WHY; a taken mode name: "That name is taken."; a Treat as without `confirm`: the 05 S46 question's text); a control box's step is "Edit <control>: <label>" |
| `flowEditor.box.value.cancel` | none | a value editor open ("No box's value is open.") | closes it; nothing changes |
| `flowEditor.boxes.edit` | `boxes?` (ids or labels; left out: the selection) | 2 or more boxes (question 3) | opens the several-box window; `{ran: true, result: <3.9's answer>}` |
| `flowEditor.boxes.set` | `value` (a key, or `label`, `activateOnPress`, `activateOnRelease`), `to` | the several-box window open and stopped | changes the window's field (nothing applied until OK) |
| `flowEditor.box.ok` / `flowEditor.box.cancel` (exist, `flow_actions.js:318-321`) | | | also the several-box window's OK and Cancel (the one dialog) |

---

## 5. Test plan

Every program change starts with its failing test; "fails today" names the code path on T2 / CS. Rust tests are plain
`cargo test -p <crate>` tests (fake env and worlds); writers write them without running cargo, and each report says,
per test, why it fails on the old code (CLAUDE.md 5, batch builds).

### 5.1 EDIT-DECL (`core/action_registry/tests.rs`, an actions crate test)

| Test | Checks | Fails today because |
|---|---|---|
| `every_kind_declares_its_box_values` | for every `action_registry::all()` kind, `box_values` is set (an empty list is not allowed: every box shows something); keys unique per kind; lines 1-3 | no field |
| `numbers_carry_a_step_inside_their_range` | every Number has `step > 0`, `min < max`, `scale > 0` | as above |
| `the_types_answer_is_unchanged` | `to_json` has no `box_values` key (`actions.types` and its golden table unchanged) | passes today (a guard) |

### 5.2 EDIT-CORE

| Test | File | Checks | Fails today because |
|---|---|---|---|
| `a_taller_box_moves_the_rows_below_it_down` | `core/flow_layout/tests.rs` | C-4: a band with an 88-px box puts the next row 32 px lower than today; boxes with no height keep today's places | `LayoutInput` has no heights |
| `the_way_in_stays_at_the_first_line` | same | a taller box's in point is at `BOX.h / 2` from its top | as above |
| `saved_places_and_tidy_keep_their_rule` | same | a saved place is kept; Tidy of a tall box spaces by its height | as above |
| `claimed_ids_is_the_cut_the_card_uses` | `core/output_devices/tests.rs` | `claimed_ids` == the ids `update_choices_from` offers, for a claim wider than the driver | no `claimed_ids` |
| `claimed_ids_keeps_the_claim_when_the_driver_lacks_the_device` | same | no driver ids for the device: the claim uncut, as `dest_modules` (`available` false) | as above |
| `boxes_using_an_osc_target_a_logical_input_and_a_mode` | `core/usages/shared_items/tests.rs` | three Send OSC boxes to Mixer give 3; a Map to Logical Device of Button 1 gives 1; a Change Mode to Combat gives 1; a box reached from two bindings counts once | no module |
| `a_box_mode_is_made_at_the_top_and_undone_after_the_box` | `core/profile_model/tests_box_mode.rs` | inside a step with a box commit: "Patrol" has no parent (a profile with Default); Undo takes the box back, then the mode; Redo the mode first | no `make_mode_for_box` |
| `the_made_modes_record_is_unchanged_for_an_insert` | same | `make_modes_for_insert` still puts a flow's mode under `MADE_MODES_GO_UNDER` after the `note_made_mode` move | passes today (the pure move's guard) |
| every `core/health/tests.rs` test, unchanged | `core/health/tests.rs` | commit 1 is a pure move (contract G 2, :68) | passes today (the move's guard) |
| `groups_name_each_box_and_input_of_one_output_in_one_mode` | `core/health/used_twice/tests.rs` | contract G 5.1: one group per (source, mode, output) with its rows; an inherited row in the child mode | `used_twice_groups` doesn't exist; `used_twice` is private (`health.rs:911`) |
| `used_twice_sentences_are_unchanged` | same | after commit 2, every `usedTwice` text of `health/tests.rs`'s fixtures for a vJoy, Xbox or Logical Device output equals today's (01 S161) | as above (a compile error is its fail-first proof) |
| `keys_mouse_osc_and_a_macros_joystick_step_are_not_used_twice` | same | two keys, two mouse buttons, two OSC sends, two Macro joystick steps to one target in one mode give no `usedTwice` (G-Q1 b, Q8 a) | Health tags them today (`health.rs:911-955` counts every `sends-output`) |
| `outputs_in_use_keeps_an_output_one_control_sends_to` | same | one control sending to vJoy 1 Button 2 gives one group with one row in `outputs_in_use` and none in `used_twice_groups`; two give one in each | no `outputs_in_use` |
| changed `rows_findings_and_count_match_the_saved_answers` | `core/health/tests.rs` | the golden without the key, mouse, OSC and Macro joystick `usedTwice` rows; every other row and count as before | fails on commit 1 (the golden changes in commit 2) |

### 5.3 EDIT-VALUES (`ui/action_editor_backend/box_values/tests/*.rs`)

| Test | Checks | Fails today because |
|---|---|---|
| `guard::every_declared_value_is_read_and_written_by_its_kind` | for every kind and key: `lines_of` shows it on a template box, a List has choices, `set_value` of a choice writes the draft and `lines_of` of the written element shows the new text | no module |
| `table::a_number_value_writes_through_the_cards_own_write` | Tempo `threshold` 0.3 -> "300 ms"; Wait `wait_ms`; the same XML as `simple_write` writes | as above |
| `osc::the_target_address_reads_the_pending_target` | with D-OWNERS' pending list, "Mixer · 10.0.0.5:9001" | as above |
| `osc::send_osc_lines_are_the_pictures` | C-4's three lines from `today-2`'s settings | as above |
| `osc::check_shared_uses_module_setups_check` | "192.168.1.20:99999" gives PORT_WHY; ":9000" gives "Type the computer to send to."; "10.0.0.5:9001" gives `OscTargetAddress` with port 9001 | as above |
| `outputs::the_vjoy_list_has_normal_used_and_not_claimed_rows` | driver 1-8, claim 1-6, Button 2 sent by Test Stick · Button 3 in Default: rows 1, 3-6 normal, 2 used with the note "used by Test Stick · Button 3" and the tooltip, 7-8 not claimed with "(not claimed)" and the tooltip; the box's own output ticked | as above |
| `outputs::a_used_output_in_another_mode_is_not_grey` | the same button sent only in a mode this box doesn't run in (no inheritance): normal (G's rule) | as above |
| `outputs::used_and_not_claimed_is_not_claimed` | a button another control sends to that the module doesn't claim: NotClaimed | as above |
| `outputs::a_not_claimed_output_is_refused` | `set_value` to Button 9 answers the tooltip sentence; nothing written | as above |
| `logical::the_input_list_is_the_boxs_kind_only` | a button box lists Logical Device buttons, `choice_label` text | as above |
| `modes::the_mode_list_ends_with_new_mode` | Default, Combat, separator, New Mode...; Combat ticked (C-7) | as above |
| `the_words_are_the_row_chips_words` | for every output kind, the joined line equals `summarize_action`'s destination | as above |
| `outputs::the_used_note_names_device_and_control` | the note and tooltip say "Test Stick · Button 3" (round 3 ruling 3), two controls "Test Stick · Button 3 and Throttle · Button 1" | as above |
| `control::a_button_shows_no_value_but_its_note` | a button control with no Note: no value lines (C-4 unchanged); with a Note "gear": one line "gear" | no module |
| `control::an_axis_as_button_shows_its_range_and_direction` | an axis treated as a button: "Treat as Button" and "-1.000 to -0.500 · from Anywhere"; `between_low` set to -0.8 writes the element as `VirtualButton::set_lower_limit` does; a low above the high is clamped | as above |
| `control::treat_as_lists_the_own_kind_and_button` | an axis: Axis, Button, the current one ticked; a button control has no `treat_as` key (`bad_args`) | as above |

### 5.4 EDIT-RULES (`ui/flow_editor_window/tests_values.rs`, `tests_boxes_card.rs`, `tests_box_lines.rs`; the Stage 1 fake env with its `value_facts`)

| Test | Checks | Fails today because |
|---|---|---|
| `one_value_change_is_one_undo_step_named_for_it` | `value_set(osc1, "address", "/a")`: one step "Edit Send OSC: Address"; Undo puts "/mixer/fader1" back; Redo again | no `value_set` |
| `an_unchanged_value_makes_no_step` | 05 S24 | as above |
| `esc_and_a_refusal_change_nothing` | `value_cancel`; a bad number; the draft is discarded (`settings_open` false after) | as above |
| `nothing_is_edited_while_running` | `value_set` and `value_edit` refused "The profile is running."; `value_choices` answers (S92) | as above |
| `a_shared_target_change_changes_every_box_and_is_in_memory` | over a fake `SharedItemsWorld`: one step with a page part in 6.1's shape; the three boxes' lines show the new address; Undo restores through the registered restore | no shared path |
| `the_restore_registered_is_the_inserts_restore` | after an insert's step and an edit's step, Undo of both plays through one restore (6.1) | as above |
| `new_mode_is_one_step_with_the_box` | `to: {new: "Patrol"}`: the mode made at the top and picked; one Undo takes both back | as above |
| `new_mode_refuses_a_taken_or_empty_name` | "combat" with Combat there: "That name is taken."; "  ": "A mode needs a name."; nothing changed, no step | as above |
| `an_in_place_edit_makes_the_open_windows_ok_refused` | the settings window open on box A, `value_set(A, ..)`: one step; the window's OK answers "This input was changed while its action editor was open." (16 S87, 05 S194) | as above |
| `an_open_value_is_cancelled_when_the_editor_closes` | 05 S26: close with a value open: nothing changed, no question | as above |
| `the_status_bar_says_editing_box_and_value` | C-5's words; C-8's "Selected: 3 boxes (Send OSC)" | status.rs has no such text |
| `chart_boxes_carry_lines_and_heights` (`tests_box_lines.rs`) | C-4: Send OSC `h` 88 with three lines; Map to vJoy `h` 56 with one; no `"line"` key on an editor box | box_json writes `"line"` (`chart.rs:745` T2) |
| `boxes_card::mixed_fields_stay_unless_changed` | three Send OSC boxes with different addresses and one Max: Max set to 2.0, OK: one step "Edit 3 boxes", every Max 2.0, the addresses kept | no module |
| `boxes_card::one_refusal_refuses_the_whole_step` | `boxes_edit` opens three drafts; the second box changed elsewhere before OK (16 S87): OK is refused, nothing changes, the window stays open | as above |
| `boxes_card::the_drafts_open_at_boxes_edit` | after `boxes_edit` the dialog holds one draft per box; Cancel discards them all (`settings_open` false) | as above |
| `control_values::a_note_change_is_one_step` (`tests_control_values.rs`) | `value_set(start, "note", "gear")`: one step "Edit Button 3: Note"; Undo puts the old Note back | no `control_values` |
| `control_values::treat_as_with_connections_needs_confirm` | an axis start with 2 connections: without `confirm` refused with "Changing how this input is treated removes the 2 connections it has now.", nothing changed; with it one step, the connections gone, the boxes kept (05 S46, S85); Undo puts them back | as above |
| `control_values::its_own_window_open_refuses_in_place` | the control box's window open: `value_set` on it is refused "The control's settings are open."; another box's value still edits (3.10 p, 16 S84) | as above |
| `control_values::the_window_and_the_box_write_alike` | `box_ok_control` and `value_set` with the same edit give the same profile (one `write_control`) | as above |
| `chart_control_boxes_carry_lines_and_heights` (`tests_box_lines.rs`) | a button control with no Note: `h` 56, its own line only; an axis as button with a Note: `h` 88, its out point at `BOX.h / 2` | `control_json` has no `"lines"` |

### 5.5 EDIT-QML (`test/qml/gremlin_style/tst_flow_value_editor.qml`, the offscreen platform asserted first; includes `a_taller_box_keeps_its_points`: an 88-unit control box's out point is at `layout.box.h / 2`, an action box's in and out points are where they are today)

Enter keeps, Esc cancels, focus loss keeps (3.10 a); ↑ ↓ and Page Up/Down on a number (C-6); a red frame and the
sentence for a bad value (C-3); a list's used row is grey with its note and clickable, the not-claimed row is dimmed
with a red "(not claimed)" and not clickable and doesn't light up (C-5b, C-5c); Tab moves to the next value; the
editor's font size is the same at 25% and 400% zoom; a control box's Treat as pick with connections asks the 05 S46
question (its title, text, **Change and Remove**, the note "Undo takes it back.") and sends `confirm: true` only on
yes; `InputBehavior.qml`'s question is unchanged in words (the pure move). Fails today: no component.

### 5.6 EDIT-E2E (`test/behaviour/test_flow_edit_in_place.py`; the program in test mode, a temporary home, `test.paths`)

Over the mock-ups' profile (T.16000M, 6 bindings, Mixer target): the box lines read as C-4 (`bindings.get` and the
window's read); `flowEditor.box.value.set` on Send OSC Address, then `flowEditor.undo` and `redo`; the Mixer address
changed from one box shows on all three, the title shows *, `profile.save` writes it into OSC's file in one write
(D-OWNERS 1.3), then Undo shows * again; Map to vJoy's choices hold a used (grey) and a not-claimed (red) row with the
record's tooltips, a set to the not-claimed one is refused, a set to the used one works (and, from G's merge, hint 3's
mark is on the box); Change Mode New Mode "Patrol" then Undo removes the mode, and New Mode "combat" is refused "That
name is taken."; with the profile running every set is `{ran: false, reason: "The profile is running."}`; "Edit
Settings of 3 Boxes..." with `boxes.set` and `box.ok` is one Undo step; F2, Tab and Esc by `window.key`; a control
box's Note set in place, then Undo; an axis control's Treat as set without `confirm` refused with the 05 S46 text and
with it one step; Health's Used twice list (`health.list {check: usedTwice}`) and the list's grey row name the same
output (16 S264).
Carry-through: the edited address is in the saved profile, in a Device Pack export and in History's entry for that save
(one write, 09 S47). Fails today: the ids don't exist.

### 5.7 Pins and guards (EDIT-E2E)

- `test_flow_value_ids.py`: the ids of section 4 declared once each in `flow_value_actions.js`; every one in
  `action_ids.txt`; the several-box menu row carries `flowEditor.boxes.edit`.
- `test_flow_value_steps.py`: each declared Number's step, range and decimals (dumped by a Rust test to
  `N/app/tests/data/box_values.json`, the `action_ids.txt` pattern) equals its field in its form's QML. The forms name
  them two ways, and the pin reads both: `stepSize` with `from` / `to`, or `stepSize` with `minValue` / `maxValue`
  (Tempo, Double Tap, Send OSC, Split Axis, Axis Delta, Smart Toggle, Chain's timeout); Map to Mouse sets
  `item.from`, `item.to` and `item.stepSize` in its `onLoaded` JS (`MapToMouseAction.qml:211-213`), read from those
  assignments.
- Guards that must keep passing: `app/tests/action_guard.rs` (every acting control has `actionId` or `noAction`),
  `test_file_sizes.py`, `test_checkbox_words.py`, `test_naming_rule.py`, `test_program_map_covers_files.py`,
  `test_spec_test_tags.py`, `test_temporary_code.py` (TMP-1254 has its tracker row in EDIT-QML's commit, round 3 ruling 4),
  `test_spec_line.py`.
- Old-code proof: every new test that compiles on the pre-merge commit is run there and must fail.

---

## 6. Seams with other groups

### 6.1 D-OWNERS: one restore per place (decided; D-OWNERS v2 final, round 3 ruling 2)

`set_page_restore` keeps one restore per `StepPlace`, the newest standing (`undo_list.rs:306-322` CS). The insert's
step and this group's shared-edit steps are both `StepPlace::FlowEditor`, so ONE function puts back both:
`OutsideOwners::page_restore()` (V2 `flow_insert/outside.rs:253`), which D-OWNERS' insert world and this group's
shared world both give. Built in V2 by D-OWNERS' core v2 (`038275392`, `21ed0e987`, `0b1649e7b`, merged at
`10d71148e`); the names below are read from that code and are the ones EDIT-SHARED writes against.

**The saved state is D-OWNERS' `OutsideState`** (pub, V2 `outside.rs:37-87`; `to_json(&self) -> Value`,
`from_json(&Value) -> Self`), the lead's general shape: each item keyed by its uid or id, as it should be, or `null`
when it shouldn't be there; the `"made"` flag is gone; OSC targets are keyed by **id**.

```rust
pub struct OutsideState {
    pub logical: BTreeMap<String, Option<Value>>,      // by uid: LogicalRow::to_json(), or None
    pub osc_inputs: BTreeMap<String, Option<Value>>,   // by uid: OscRow::to_json(), or None
    pub osc_targets: BTreeMap<String, Option<Doc>>,    // by id: {id, name, host, port}, or None
}
// JSON: {"logical": {uid: row|null}, "oscInputs": {uid: row|null}, "oscTargets": {id: target|null}}
```

An in-place edit builds its own `PagePart` from it (`before` = the item as it was, `after` = as edited; D-OWNERS 7.1)
and registers the same `world.restore()`. The restore (`OutsideOwners::restore`, private `set`, V2 `outside.rs:245`,
:265) sets each item to its value: **null** takes it out (`take_out_target_unsaved`, `take_out_input_unsaved`,
`take_out_unsaved`); a **present** item is replaced **in place**, keeping its position
(`LogicalDeviceRows::replace_unsaved(row: &Value) -> RowsResult<bool>`, V2 `logical_device.rs:257`;
`OscDevice::replace_input_unsaved(row: &Doc) -> Result<bool, RowError>`, `osc_device.rs:333`;
`OscDevice::replace_target_unsaved(target: &Doc) -> Result<bool, String>`, :347), so an Undo of a rename from the box
gives the Logical Device page and the chart's port numbers back exactly; an **absent** item (each replace answers
Ok(false)) is put back **at the end**, as the insert first made it (`put_back_unsaved`, `create_from_row`,
`add_target_unsaved`). Take-outs first (targets, OSC inputs, Logical Device inputs), then put-ins; never refuses (a
failure is one log line); notices on the next main-thread turn. D-OWNERS' fail-first tests pin it
(`an_in_place_edit_of_logical_input_2_of_3_is_undone_where_it_is`, the OSC input's and the target's).

**The reader call:** `OscDevice::targets_unsaved() -> Option<Vec<Doc>>` (:339): the targets changed in memory and not
saved yet; `None` when nothing waits (the file's list stands). `ValueFacts.osc_targets` and `edit_shared` read it first
(3.3, 3.7).

This group's edit is `before` = the old row, `after` = the new one; the insert's is `before` = null, `after` = the
row. Only a Logical Device input's name and a target's host and port are edited from a box in this batch; nothing
edits an OSC input in place here, though the restore handles one. This group writes no file of D-OWNERS'.

### 6.2 The "used" rule (round 3 ruling 1: EDIT-CORE builds its one owner; round 3 ruling 3: control names)

The grey state is Health's Used twice rule (16 S264: one finding), not a second rule. G-CORE (Stage 3) is held for
the user's Stage 2 check and not written, so **EDIT-CORE builds the rule's one owner in this batch**, in contract G's
own shape and steps (contract G 2 :68-69, 3.1 :163-173; the G2-CORE brief's commits 1-2, used-twice part):

```rust
// core/health/used_twice.rs (EDIT-CORE)
pub struct UsedTwice {
    pub mode: String,        // row.mode (the child mode for an inherited row)
    pub target: Target,      // health.rs:79-92
    pub shown: String,       // the target's text, as today's sentence names it
    pub rows: Vec<usize>,    // indexes into rows; row.path[0] is the box id (health.rs:801)
}
/// Every counted output in use: one group per (source, source path, mode, output) with the rows that send to it,
/// kept when at least one input sends to it (the key `used_twice` builds today, health.rs:912-930).
pub fn outputs_in_use(rows: &[Row]) -> Vec<UsedTwice>;
/// The groups of outputs_in_use with two or more different inputs (device, input type, input id): Used twice.
pub fn used_twice_groups(rows: &[Row]) -> Vec<UsedTwice>;
/// G-Q1 b and Q8 a: Target::Vjoy, Target::Xbox, Target::Input(UUID_LOGICAL_DEVICE, ..) count; keys, mouse buttons
/// and motion, OSC and a Macro's joystick step don't.
pub fn counted_by_hint(target: &Target) -> bool;
/// Health's check, from used_twice_groups; sentences unchanged ("<n> inputs send to <output> in the <mode> mode.").
pub(super) fn used_twice(rows: &[Row]) -> Hits;
```

`outputs_in_use` is the one function contract G doesn't have: `used_twice_groups` is defined as its two-or-more
cut, so the two can't disagree. EDIT-VALUES calls it over `health::rows_of(profile, "open", "", "", facts)`
(`health.rs:741`, the call hint 3 makes) and keeps a group as Used when its target is the row's vJoy output, its mode
is one this box runs in (inheritance counted: the child mode of an inherited row), and one of its rows is another
control's (a different device, input type or input id).

**What contract G must drop** (for the box; the lead tells main): G-CORE's commit 1 (the pure move of `used_twice`)
and, from commit 2, `UsedTwice`, `used_twice_groups`, `counted_by_hint`, Health's `used_twice` made from the groups,
the Health golden's G-Q1 b rows, and the tests of its 5.1 marked `used_twice::tests` (with the changed
`rows_findings_and_count_match_the_saved_answers`). G1 then merges only G-FORMAT. G-CORE keeps `core/hints.rs`,
`hints/graph_rules.rs`, `hints/outputs.rs` (hint 3 calls `used_twice_groups` from EDIT-CORE's file) and its hint tests,
and its brief's base becomes the Stage 2 head with this batch merged. The G2-CORE brief's open point 2 (a Macro's
joystick step) is already answered by the user (Q8 a, `notes/decisions.md:130`: neither) and is built here.

**Naming controls (round 3 ruling 3).** The list's grey note and its tooltip name each other control as "<device> ·
<control>" ("used by Test Stick · Button 3"; "vJoy 1 Button 2 is used by Test Stick · Button 3. Two controls may
overwrite each other."), the record's own words (answer 5, 16 S327, C-5b). The device is the chart's device name
(`device_name`, as `control_json` gives it, `chart.rs:603-624` T2), the control the chart's control label
(`Names::input_label`). Hint 3 (Stage 3) names controls its own way: contract G :234 takes `Names::input_label`
alone ("is also set by Button 3", S263's example). **The two differ on purpose**: the list names the device because a
list row has no other context; hint 3's note sits on the chart, under the control's lane. Recorded here so G-UI and
EDIT-SPEC keep both; a change to either is the user's.

### 6.3 Others

| Seam | This group gives | The other gives |
|---|---|---|
| The Library's How it flows (B, CS `how_it_flows.rs:24`, :104) | nothing in this batch; at merge step 3, `box_lines::box_lines_json` for its boxes | B: keeps `lone_box_line` in this batch (ruling 3); step 3 is the lead's merge-only lines in B's file, or B's own commit |
| Insert (D-EDIT) | the same restore (6.1) | D-EDIT registers it before the insert's step (D-OWNERS 2) |
| Made modes (D-CORE) | `make_mode_for_box` over the shared `note_made_mode` (2.3) | its record and Undo order, unchanged |
| Hint 3 (G, Stage 3) | `core/health/used_twice.rs` (6.2); nothing drawn; a set to a used output is an ordinary step | G's mark on the box after the change, from `used_twice_groups` |
| Preview (F, stage 3) | `FlowBox.qml` value lines | F's lit and value notes stay below the box (`FlowBox.qml:206-229`), placed under the box's new height; F's status words in status.rs beside this group's merge-only lines |
| The control box settings window (Stage 1, CONTROLBOX) | `control_values::write_control` (3.11), the one body `box_ok_control` and `value_set` call | unchanged rules; `InputBehavior.qml`'s question words through `treat_as.js` |

### 6.4 The central gates contract (round 3 ruling 6; `claude/plans/2026-12-24-binding-flow-central-gates-contract.md`, 851 lines when read)

Each file both contracts touch, and whose it is:

| File | This contract | The gates contract | Whose |
|---|---|---|---|
| `core/flow_layout.rs` | EDIT-CORE owns (`LayoutInput.heights`, the row step) | ~12 merge-only lines (`pub mod central;`, three `Laid` fields, `saved_place`'s shift) | **EDIT-CORE's**; the lead merges the gates' lines after it |
| `core/flow_layout/arrange.rs` | EDIT-CORE, if the row step lives there (its report says) | nothing (E-4) | EDIT-CORE's |
| `ui/flow_editor_window/chart.rs` | merge-only (the lead's, 2.3: `box_json`'s `"lines"` and `"h"`, `control_json`'s, `size_json`; nothing deleted in this batch) | ~15 merge-only lines (`central_json::build`, the lane's `"central"`, `binding_json`'s `"through"`, `size_json`, the box origin's shift) | **the lead's merge-only lines for both**. The gates contract's E-1 says EDIT-RULES owns chart.rs and deletes `box_line` / `settings_line`: since round 2 (ruling 3) neither holds; they go at merge step 3. To be corrected there |
| `ui/flow_editor_window/status.rs` | merge-only (the lead's, 2.3) | nothing | the lead's merge-only lines; the gates contract's E-2 ("EDIT-RULES owns") to be corrected |
| `ui/flow_editor_window.rs` | merge-only (mods, `Dialog::Boxes`, `value_edit`, `write_control`'s move) | merge-only (`mod central_json;`, its tests mod) | the lead's, both |
| `ui/flow_editor_window/tests.rs` | merge-only (`value_facts` on the Fake, the `"line"` read) | the pins of its 6.6 | the lead's, both |
| `qml/FlowBox.qml` | EDIT-QML owns | 3 merge-only lines (`pathHover` and the out point in `Style.accent`) | **EDIT-QML's**; the gates' lines merged after it |
| `qml/flow_hit.js` | EDIT-QML owns (`node.h`, `valueAt`) | nothing (its hits are in `flow_central.js`) | EDIT-QML's |
| `qml/flow_cull.js` | not owned; it reads `layout.box.h` at :161, :181, :284, :430, :560 (T2), which a taller box needs as `node.h` | GATES-QML owns it | **GATES-QML's**; EDIT-QML's `node.h` lines there are merge-only from its report (the gates contract's E-6) |
| `qml/FlowLane.qml` | merge-only (the FlowBox delegate's `editable`, the open value) | merge-only (the pieces and central Repeaters; `paused` dropped) | the lead's, both |
| `qml/FlowCanvas.qml` | merge-only (F2, the value press, the double-click away from values, the overlay) | merge-only (`hoverStart`, `centralLit`, `centralNote`, the hover) | the lead's, both; one `onPositionChanged` holds both groups' lines |
| `claude/program-map/16-binding-flow.md`, `qml/help/binding_flow_editor.js`, the glossary | EDIT-SPEC, first | GATES-SPEC, after EDIT-SPEC's commit (its E-10) | one writer at a time: EDIT-SPEC, then GATES-SPEC; S102 gets both sentences |

The gates contract's E-3 ("the control boxes keep `BOX.h`") changes with round 3 ruling 5: a control box with values grows
by 16 per value line (3.11), but its out point stays at `BOX.h / 2` from its top, so a path's start point and the gates'
places are as that contract assumes; only the band's row step follows the taller box. Its E-9 ("gates hold no values;
F2 and Tab never stop on them") is this contract's 1.3. No file is owned by both.

---

## 7. Merge order

| Step | What | Why |
|---|---|---|
| 0 | EDIT-SPEC's spec commit on `spec/stage2-answers`, docs only: BF-G41 closed (13: the calls of section 4, S174, S175), BF-G42 closed (16: the details of 3.6, 3.10, 3.11 and section 10; S83's title for several boxes, "Edit Settings of 3 Boxes · Send OSC"), the answers to section 9 (S328's last sentence under question 1 a), the glossary rows of section 10; 01 S275's Health part tagged stage 2 (round 3 ruling 1) | change control; the record: "after the spec is updated with these answers"; spec pass 3 (`6ac6810b5`) holds the answers themselves, pass 4 (`397810cfd`) their tags |
| 1 | on V2 (`16572bf54`: D-OWNERS' core v2 is in it, round 3 ruling 2): one batch, EDIT-DECL, EDIT-CORE, EDIT-SHARED (box: core; PC: ui, app), EDIT-VALUES, EDIT-RULES, EDIT-QML, EDIT-E2E, written at once from this contract and merged together (they code against each other: the Stage 1 pairing rule). Nothing waits for G-CORE (round 3 ruling 1) | inside: EDIT-CORE's pure moves first (`used_twice` to `health/used_twice.rs`, `claimed_ids`), the lead's pure moves (`note_made_mode`, `write_control`), then the rest; TMP-1254's comment and row arrive in EDIT-QML's commit, chart.rs's comment as the lead's merge-only line in the merge commit |
| 2 | with it | EDIT-SPEC's Help and map fragment (the map: `core/health/used_twice.rs` on page 01 section 2 as Used twice's one owner, the new files of 2.1 on page 16) |
| 3 | after B's branches holding `how_it_flows.rs` are merged, before the one batch build | How it flows moves to `box_lines::box_lines_json` (`how_it_flows.rs:24`, :104, its tests `tests/how_it_flows.rs:86`, :95), which leaves `lone_box_line`, `box_line`, `settings_line` and `curve_words` (chart.rs) and `FlowBox.qml`'s `node.box.line` read with no caller: they are deleted in that same commit (the change that makes them unused), chart.rs:234-235's known gap closes, and TMP-1254 is closed in the tracker. The lead's merge-only lines, or B's own commit if B is still writing |
| 4 | after step 1 | the central gates contract's merge-only lines in `core/flow_layout.rs`, `chart.rs`, `FlowBox.qml` (6.4), merged after this group's |

Lead's checks at the merge: the merge-only lines of 2.3, `write_action_ids`, the box values dump for 5.7, the compile
check (clippy and fmt), then the one batch build, the full run and the picture compare against C-4, C-5b, C-5c, C-6 to
C-8 (and C-9 for the control box, question 5) at the user's size (memory: picture compare before install).

---

## 8. Risks

1. **One restore for the FlowEditor place** (6.1): decided and built (D-OWNERS v2, V2 `0b1649e7b`). Left: EDIT-SHARED's
   in-place edit must name only the item it edited in `before` and `after`, or the restore would touch others.
2. **The layout's box height** reaches beyond the chart: `select_area` (`flow_editor_window.rs:703` CS uses `BOX.h`),
   `size_json`, the drop ghost (`FlowCanvas.qml:639-640`), `flow_hit.js`, `flow_cull.js` (:161, :181, :284, :430,
   :560 T2; GATES-QML's file, 6.4), `FlowLane.qml:76`, B's How it flows (`how_it_flows.rs:154-157` CS), Tidy, Align and
   Distribute, and now the control boxes (3.11). Each must use the box's own `h`; EDIT-CORE lists every `BOX.h` use in
   Rust and EDIT-QML every `layout.box.h` use in QML with its file:line in their reports (`git grep`), and the lead
   routes the ones in other owners' files.
3. **Shared editor files** with B, C, D, F, G and the central gates group (2.3, 6.4): this group keeps its rules in new
   files and gives one-line hooks; chart.rs and status.rs only place what `box_lines.rs`, `values.rs`, `boxes_card.rs`
   and `control_values.rs` make.
4. **The Used twice split lands in Stage 2** (round 3 ruling 1): Health's built behaviour changes in this batch (G-Q1 b, Q8 a:
   keys, mouse, OSC and a Macro's joystick step are no longer Used twice), a Stage 3 change brought forward. Approved by
   the user (Stage 2 question 48 of the readable list, contract G-Q1; S275 "all approved"); EDIT-CORE's commit says
   it; G-CORE's brief must drop the moved parts before it is written (6.2), or two writers would own one file.
5. **Lock order (R7):** every family write takes the profile's lock itself; none may run inside `record_step` or
   `self.read` (3.4 steps 3-4). A test drives a write inside a fake env that panics on a nested lock.
6. **A draft per in-place change** sets `settings_open` and back (`box_drafts.rs:111`, :187): its owner tells the pages
   with one notice per turn (`box_drafts.rs:199-202`); EDIT-RULES checks the pages' Undo bar sees no flicker (one
   notice, or none, per change) in `tests_values.rs`.
7. **27 declarations against 27 forms**: a step that drifts from its form is caught by `test_flow_value_steps.py`,
   which reads both ways the forms name their range and Map to Mouse's JS (5.7); the control box's numbers are pinned
   against `FlowControlSettings.qml` the same way.
8. **The card can't pick an unclaimed vJoy button today** (`output_devices.rs:289-291` offers claimed ids only; the
   saved unclaimed one is kept as "⚠", :449-487): S328's last sentence says "as today". Question 1.
9. **No Logical Device kind change exists** anywhere today (`LogicalRows` has `set_label`, `set_user_label`,
   `set_hide_system`, `set_member_group`, no kind setter; the Logical page renames only,
   `backends/logical_layout.rs:351`): S326's refusal has nothing to refuse yet. Question 2.
10. **File sizes:** `flow_editor_window.rs` 1173 (T2) + ~50 (with `write_control`'s move out, ~-15); `chart.rs`
    changes by a few lines in this batch and drops ~95 at step 3; `health.rs` 1119 -> ~1075; every new file is planned
    under its limit.
11. **Spec pictures vs words:** C-5 showed "used by Test Stick · Button 3" in red; the record and C-5b make it grey with
    the tooltip (answer 5); C-3's port sentence is the program's PORT_WHY (3.10 j); no picture shows the control box's
    values (question 5).
12. **Two owners of a box's words between steps 1 and 3** (ruling 3 of round 2): the editor's `box_lines` and the
    Library's `lone_box_line`; TMP-1254 tracks it, and step 3 comes before the batch build, so no build shows both.
13. **"That name is taken." is QML text** (`DialogManageModes.qml:93`, :109) with no Rust constant: the box's refusal
    repeats it; the words table and 5.4's test pin both to the same sentence.
14. **The control box's Treat as in place removes connections** (05 S46): refused without `confirm`, asked on a click;
    the question's words have one owner (`treat_as.js`), and `InputBehavior.qml` keeps its words (a pure move, its own
    test in 5.5).

---

## 9. Questions that need the user

Overall recommendation: **a for every question.** The draft is written to the a answers; each says what changes
otherwise.

**1. A vJoy button the output module doesn't claim: should the box's full settings window be able to pick it?**

    Your answer 6 says the quick list on a box doesn't offer an unclaimed button, and that "the full settings card can
    still pick it, as today". The spec holds those words as the last sentence of 16 S328: "The full settings window can
    still pick it, as today." But the settings window can't today: its vJoy list offers only the buttons the output
    module claims (05 S118: "only offer claimed ids the vJoy device really has"), and a box already saved with an
    unclaimed button shows it as "⚠ Button 9" in red with its reason. So "as today" and "can still pick it" don't
    match. Example: vJoy 1's output module claims Buttons 1-6, and you want a box to send to Button 9.

    - a) (recommended) Keep the settings window as it is today: it lists the claimed buttons only and keeps a saved
      unclaimed one shown in red. To use Button 9 you claim it in Output Module Setup first, which is what the
      tooltip says. **This changes the spec**: S328's last sentence becomes "The full settings window lists only the
      claimed buttons, as today (05 S118); a box saved with an unclaimed one shows it in red." 05 S118 stays. Why: it
      keeps one rule for both lists and is what the program does now. Effort: no code; the spec sentence 1-4 min
      (timings.md: planning and build chains, Sonnet non-cargo fixes and docs).
    - b) The window's list also offers the unclaimed buttons, marked "(not claimed)" in red, and they can be picked
      there; the box then shows its "can't send" mark. S328 stays as written; 05 S118 changes. Effort: 3-8 min for the
      picker change in `core/output_devices.rs` and `VJoySelector.qml` with its tests (timings.md: agent fix /
      feature / docs), plus 1-4 min for the spec line (timings.md: planning and build chains, Sonnet non-cargo fixes
      and docs).

**2. A Logical Device input's Kind (Button, Axis, Hat): where can it be changed?**

    Your answer 3 refuses a kind change while boxes use the input, and the spec holds your sentence (16 S326): "Gear
    lever is used by 2 boxes as a button. Change them first, or make a new input." But no kind change exists in the
    program today: the Logical Device page renames an input and nothing else. From a box, the input is always used by
    at least that box, so a kind change started on the box would always be refused. Example: "Gear lever" is Logical
    Device Button 1, used by two Map to Logical Device boxes, and you want it to be an axis.

    - a) (recommended) No kind change in this work. The box's list picks among the inputs of the kind the box takes,
      and the input's name is edited in place. S326 stays in the spec, ready for the day a kind change is added to
      the Logical Device page. Why: from a box it could only ever be refused. Effort: none.
    - b) Add a Kind list beside the name, on the box and in the settings window, refused with your sentence whenever
      any box uses the input (so from a box it is always refused unless the box is changed first). Effort: 10-16 min
      for a new in-memory kind change in the Logical Device owner, its Undo, the refusal and tests (timings.md: agent
      fix / feature / docs, Opus new shared owner or feature).
    - c) Add the kind change to the Logical Device page instead (where an unused input can be changed), refused with
      your sentence when boxes use it; nothing on the box. Effort: 10-16 min for the same owner change as b)
      (timings.md: agent fix / feature / docs, Opus new shared owner or feature), plus 3-8 min for the page's control
      (timings.md: agent fix / feature / docs).

**3. "Edit Settings of 3 Boxes...": what should the window for several boxes hold?**

    Your answer 1 says: "Edit Settings... opens today's settings card for the full form and for several selected
    boxes." The spec holds it twice: 16 S83 says the box settings window "holds the full form and also serves several
    selected boxes at once", and 16 S324 says Edit Settings... opens it "for the full form and for several selected
    boxes at once". Picture C-8 shows one window for the three selected boxes, "(mixed)" in each field where they
    differ, and OK as one Undo step. Today's settings window is each kind's own form (27 forms, one file each), and
    none of them has a "(mixed)" state, so today's window can't show C-8 for several boxes without changing all 27
    forms. Example: three Send OSC boxes with different addresses and the same Max, and you want to set every Max to
    2.0 at once.

    - a) (recommended) A window made for several boxes: the values the boxes show (the ones you edit on the box,
      without the summary-only ones and the shared items), plus Label and Activate on press / release, with "(mixed)"
      in each field that differs. For boxes of different kinds it offers Label and Activate only. **This departs from
      your answer 1's words**: for several boxes it is not today's settings window and not the full form (one box's
      Edit Settings... still opens today's full window). Why: it gives exactly what C-8 shows, works the same for
      every kind, and changes none of the 27 forms. The spec changes: S83's "also serves several selected boxes at
      once" and S324's "and for several selected boxes at once" name the new window instead. Effort: included in this
      contract (EDIT-RULES' `boxes_card.rs` and EDIT-QML's `FlowBoxesSettings.qml`, section 11).
    - b) Today's window, each kind's whole form, with "(mixed)" added to every field of all 27 forms. This matches
      your words and C-8. Effort: 27-108 min of agent time for the forms (timings.md: planning and build chains,
      Sonnet non-cargo fixes and docs, 1-4 min a form, times 27), plus a test for each form (no timing data yet; rough
      guess 1-2 min a form, 27-54 min); shorter on the wall when split over several agents.
    - c) Today's window for the first box's whole form, with a line above it naming the fields where the boxes differ;
      a field you change is written to all the boxes. This matches your words but not C-8's "(mixed)" fields.
      Effort: 10-16 min more than a) (timings.md: agent fix / feature / docs, Opus new shared owner or feature).

**4. "New Mode..." in a Change Mode box's mode list: where does the new mode go, and what if the name is taken?**

    Your answer 2 says: "A shared item edited from the editor (an OSC target, a Logical Device input, a mode) follows
    the insert rule (D-Q10 a): changed in memory, the profile shows *, Save writes it, one Undo step in the editor's
    list." D-Q10 a covers exactly those four things: the change is made in memory, the file that holds it is marked
    *, the next Save writes it, and it is one Undo step. All three options below keep all four. D-Q10 a does not say
    where a new mode goes in the mode list or what happens when its name is already there, and that is what this
    question asks. Picture C-7 shows "New Mode..." at the end of the mode list: you type a name, and Enter makes the
    mode and picks it for the box, as one Undo step. Two parts of the program already make modes, and they differ:
    Manage Modes' New Mode puts the mode at the top level and refuses a name that is there with "That name is
    taken."; inserting a flow makes the modes the flow brings under Default and quietly uses a mode whose name is
    already there. The lead chose a) overnight; you may overrule it. Example: the profile has Default and Combat; you
    type "Patrol", or you type "combat".

    - a) (recommended) As Manage Modes does: "Patrol" is made at the top level, beside Default and Combat; "combat"
      is refused with "That name is taken." and nothing changes. Why: making a mode yourself from a box is the same
      act as making it in Manage Modes, so it behaves the same, and a typo of an existing name is caught instead of
      quietly picked. Effort: included in this contract.
    - b) As a flow's insert places its modes: "Patrol" is made under Default; "combat" is refused with "That name is
      taken.". Effort: none beyond this contract (the insert's place, `MADE_MODES_GO_UNDER`, instead of the top).
    - c) Exactly as a flow's insert does both: "Patrol" is made under Default, and "combat" quietly picks the existing
      Combat. Effort: none beyond this contract (the insert's own call as it is).

**5. The control box's values on the chart: how should they be shown?**

    16 S85 says a control box's Treat as, its virtual button settings and its Note are edited in place, by a click on
    the value, like every other box (your direction: every box in the editor can be edited directly). Today a control
    box shows its name ("Throttle · Axis 3") and one line under it ("your control", "Combat's own", or "axis as
    button"); it shows none of these values, and no approved picture shows them (C-4's control boxes are buttons with
    no Note, so they show nothing new under any option). Example: the throttle's Axis 3 is treated as a button that
    fires between -1.000 and -0.500 when entered from anywhere, and its Note is "gear".

    - a) (recommended) Keep today's line first and add one line per value after it: "Treat as Button", then
      "-1.000 to -0.500 · from Anywhere", then "gear". A value that doesn't apply has no line: a button has no Treat
      as, and an empty Note has no line (F2, Tab and Edit Settings... reach it). Each line makes the box 16 px taller;
      its connection point stays on the first line. A button with no Note looks exactly as today. A picture (C-9) of
      this is drawn and shown to you before it is coded. Why: it is the smallest change that lets every value be
      clicked, and it keeps C-4. Effort: the picture 1-4 min (timings.md: DESIGN-MOCK round 3 with the drawing kit,
      about 1 min a picture, estimate 2-4 min); the code is in this contract (section 11).
    - b) As a), but an empty Note shows a faint "Note" line, so a Note can be added with one click. Every control box
      grows by 16 px, so C-4's chart changes. Effort: the same as a).
    - c) No value lines: a click on the control box's line opens a small card in place with the three fields (Treat
      as, the virtual button, the Note). The chart stays as today, at one click more per edit. Effort: no timing data
      yet; rough guess 5-10 min more for EDIT-QML.

### 9.1 Open items for the lead (not the user's questions)

- **O1** closed (round 3 ruling 1): EDIT-CORE builds `core/health/used_twice.rs` with `outputs_in_use`.
- **O2** closed (round 3 ruling 5): the control box is E10 (3.11).
- **O3** closed (round 3 ruling 4): TMP-1254.
- **O4** closed (round 3 ruling 2): D-OWNERS v2's names are in 6.1.
- **O5.** The refusal words for a shared item that is gone while its value is open: EDIT-SHARED takes the box's
  existing "can't send" words for it and names them in its report; any new sentence goes to the words table for the
  user.
- **O6.** Tell main that contract G drops G-CORE's commit 1 and the Used twice part of commit 2 (6.2) before the
  G2-CORE brief is written; the brief's base becomes the Stage 2 head with this batch merged.
- **O7.** The central gates contract's seam lines E-1 and E-2 (chart.rs and status.rs owned by EDIT-RULES) and E-3
  (control boxes keep `BOX.h`) are out of date (6.4); its writer or the lead corrects them.
- **O8.** `qml/InputBehavior.qml` has no Stage 2 owner on `s2/b-libpanel`, `s2/b-libways`, `s2/c-ui` or V2 (checked in
  round 3: no commit touches it); EDIT-QML's pure move there is safe unless a later Stage 2 branch takes it.

---

## 10. Words (for the words table; from the approved pictures and record unless marked new)

| Where | Words | From |
|---|---|---|
| shared value note | "<item> is used by N boxes. Enter changes all N; Esc cancels." | C-2 |
| shared value note, one box | "<item> is used by 1 box (this one)." | picture A-2 |
| vJoy list, used row's note | "used by <device> · <control>" (for example "used by Test Stick · Button 3"), small grey words after the name; several joined with ", " and " and " | C-5b; round 3 ruling 3 |
| vJoy list, used tooltip | "vJoy <n> Button <b> is used by <device> · <control>. Two controls may overwrite each other." | record item 5, 16 S327 |
| vJoy list, not claimed | "(not claimed)" in red; tooltip "vJoy <n> Button <b> isn't claimed. Claim it in Output Module Setup first." | record item 6, 16 S328, glossary |
| kind change refused | "<input> is used by N boxes as a <kind>. Change them first, or make a new input." (one box: "used by 1 box"; for example "Gear lever is used by 2 boxes as a button. Change them first, or make a new input.") | record item 3, 16 S326 |
| number note | "↑ ↓ to change by <step>" | C-6 |
| status bar | "Editing: <box> · <value> (Enter keeps it, Esc cancels; one Undo step)"; "Selected: 3 boxes (Send OSC)" | C-5, C-8 |
| box menu | "Edit Settings of N Boxes..." | C-8 (the OSC page's own form) |
| several-box window | "(mixed)"; title "Edit Settings of 3 Boxes · Send OSC" | C-8; new (the title) |
| mode list | "New Mode..."; refusals "That name is taken." and "A mode needs a name." | C-7; Manage Modes (`DialogManageModes.qml:93`) and `add_mode` (`modes.rs:345`) |
| control box values | "Treat as <Kind>"; "<low> to <high> · from <Anywhere/Above/Below>"; "On <directions>"; the Note's text | new (question 5; the window's own field words, `FlowControlSettings.qml`) |
| Treat as in place | the 05 S46 question's title, text and **Change and Remove** as the window's (`InputBehavior.qml:38-43`); its note in place "Undo takes it back." | the window; new (the in-place note) |
| control box refused | "The control's settings are open." | new (3.10 p) |
| step names | "Edit <box>: <label>", "Edit <item>: <label>", "Edit <control>: <label>", "New mode <name>", "Edit 3 boxes" | new (16 S86's form) |
| `box.value.cancel` reason | "No box's value is open." | new (as "No box's settings are open.", `flow_actions.js:111`) |

---

## 11. Writers, effort and split

| Agent | Where | Files | Job | Why parallel / why one |
|---|---|---|---|---|
| EDIT-SPEC | PC, first | spec 16, 05, 13, 01; glossary; `qml/help/binding_flow_editor.js` and `qml/help/tools.js:810` (Health's Used twice sentence, which EDIT-CORE's commit 2 makes stale: it becomes 01 S161's "only vJoy, Logical Device and Xbox outputs count"; round 3 check should-fix 3); map fragment | BF-G41 and BF-G42 closed from sections 3.10, 3.11, 4 and 10, the answers to section 9, S275's tag, then Help and the map rows | docs only; first, as change control asks |
| EDIT-DECL | box | `core/action_registry.rs`, 27 `actions/src/<kind>.rs` | the `BoxValue` type and each kind's values (3.1, 3.2) | own files; the shape is fixed here |
| EDIT-CORE | box | `core/flow_layout.rs` (and `arrange.rs` if the row step is there), `core/output_devices.rs`, `core/usages/shared_items.rs`, `core/profile_model/box_mode.rs`, `core/health.rs`, `core/health/used_twice.rs`, the Health golden | box heights, `claimed_ids`, `boxes_using`, `make_mode_for_box`, the Used twice move and split with `outputs_in_use` | own files; core only |
| EDIT-SHARED | box (core), PC (ui, app) | `core/flow_insert/shared_edit.rs`; `ui/backends/flow_shared.rs`, `app/flow_editor_host/shared_world.rs` | the in-memory shared edits and the world | own files; codes to 6.1's built names; the core part first, the ui and app parts code to its signature in 3.7 |
| EDIT-VALUES | PC | `ui/action_editor_backend/box_values*` (with `control.rs`) | readers, choices, checks (`check_shared`), writes per kind and for the control box | own files; codes to 3.1, 3.3, 3.6, 3.7, 3.11 |
| EDIT-RULES | PC | `ui/flow_editor_window/values.rs`, `boxes_card.rs`, `box_lines.rs`, `control_values.rs` and their tests | the in-place rules, New Mode..., the several-box window, chart_json's lines and heights, the control box's rules, the status words | own new files (chart.rs and status.rs are merge-only); codes to 3.3-3.11 with a fake world |
| EDIT-QML | PC | `qml/FlowBox.qml`, `FlowValueEditor.qml`, `FlowValueList.qml`, `FlowBoxesSettings.qml`, `flow_values.js`, `flow_value_actions.js`, `treat_as.js`, `flow_hit.js`, `InputBehavior.qml`'s move, TMP-1254's tracker row | drawing and the in-place editors, the ids, the control box's lines (after question 5's picture) | own files; codes to 3.5, 3.6, 3.11 and 4 |
| EDIT-E2E | PC | `test/behaviour/test_flow_edit_in_place.py`, two pins | the real path, carry-through, pins | test-only, beside the writers |

Left out: a separate carry-through agent (the values are box settings, so Library, Export, Restore, History and the
Device Pack carry them unchanged; EDIT-E2E checks Save, Export and History in 5.6); a separate app-wiring agent (two
small files, EDIT-SHARED's); a separate Used twice agent (EDIT-CORE's core files, one crate, and the move and the
split must be in order); the merge-only lines of 2.3 and step 3 (the lead's, in other owners' files); the central gates
contract's work (its own writers, 6.4). Eight agents (three on the box, five on the PC), inside the 20-agent cap with
no heavy build running.

**Effort** (no timing data for a batch of exactly this kind; quoted from timings.md's nearest kinds):
- EDIT-SPEC 4-8 min (timings.md: planning and build chains, Sonnet non-cargo fixes and docs, 1-4 min, for four pages
  and the gaps).
- EDIT-DECL 5-15 min (timings.md: agent fix / feature / docs, Sonnet contract work 5-15 min; measured REG 3 min,
  2026-12-23 wave 0).
- EDIT-CORE 10-16 min (timings.md: agent fix / feature / docs, Opus new shared owner or feature), plus the Used twice
  move and split: no timing data for that increment; rough guess 5-8 min more.
- EDIT-SHARED 10-16 min, EDIT-VALUES 10-16 min, EDIT-RULES 10-16 min (timings.md: agent fix / feature / docs, Opus new
  shared owner or feature); the last two are the largest and carry the control box, so expect the top of the range
  or past it (Stage 1's Opus writers took 17-21 min, timings.md: 2026-12-23 wave 0).
- EDIT-QML 15-35 min (timings.md: 2026-12-23 wave 2 on the PC, writers' write time 15-35 min; about 1,500 new QML and
  JS lines with the control box, larger than 3-8 min's agent fix kind).
- EDIT-E2E 3-8 min (timings.md: agent fix / feature / docs).
- **The control box's cost** (round 3 ruling 5): one more file and its tests in EDIT-VALUES (~200 + ~250 lines), two in
  EDIT-RULES (~180 + ~300), ~150 QML lines and `treat_as.js` in EDIT-QML, the C-9 picture 1-4 min (timings.md:
  DESIGN-MOCK round 3 with the kit); no timing data for the increment; rough guess 3-6 min more for each of the three
  writers, inside the wave's wall below.
- Each writer's check: about 2 times its write time on the wall (timings.md: planning and build chains, a checked item),
  so 20-32 min for a 10-16 min Opus writer and 30-70 min for EDIT-QML; the checks run beside the other writers.
- Wall for the wave with its checks: 50-85 min (timings.md: planning and build chains, a wave 50-85 min; the
  2026-12-23 wave 2 on the PC took 51 min with check and apply). Then the lead's merge with the merge-only lines
  (about 4 min for 5-8 branches, timings.md: merge of N branches), the compile check (about 4 min plus 5-20 min per
  fix, same row) and the one batch build and full run (8-10 min, timings.md: full test run + lint).

---

## 12. The box writers' briefs (round 3 ruling 7; ready to copy to `Z:/projects/program-plugins/review/edit-on-chart-contract.md`)

Copy from "### For main" to the end of this section, with this contract beside it as
`Z:/projects/program-plugins/review/edit-on-chart-contract-full.md` (the writers read its sections by number).

### For main

Three box writers for the Binding Flow Editor's edit-on-the-chart batch (Stage 2, its own side branch). Base: the box's
`s2/core-stack-v2` at `16572bf54` (D-OWNERS' core v2 `0b1649e7b` is in it). One branch each, cut from that head:
`s2/edit-decl`, `s2/edit-core`, `s2/edit-shared-core`. They start once EDIT-SPEC's spec commit is on
`spec/stage2-answers` (main gets its SHA from the lead). They write against the full contract
(`edit-on-chart-contract-full.md`); its section numbers below. Hand back per writer, as D-OWNERS did:
`src/s2-edit-<name>.bundle` (range `16572bf54..s2/edit-<name>`) with head and sha256, and
`findings/s2-edit-<name>.md` (per commit: what, the fail-first proof of each new test, the checks, before and after
line counts). Contract G changes with this batch: G-CORE's commit 1 and the Used twice part of its commit 2 move to
EDIT-CORE (section 6.2, "What contract G must drop"); the G2-CORE brief is rebased onto this batch before it is
written.

Every writer, all three:
- Change control: the spec is `claude/program-map/` on `spec/stage2-answers` (16, 05, 13, 01). Behaviour follows the
  spec; a change that would add, change or contradict a spec statement stops and asks main, who asks the lead. Every
  commit has `Spec: <page> <S refs>` or `Spec: none (no behaviour change)` and ends with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (Sonnet writers name their model).
- No temporary code is planned for you; if you find you need any, stop and ask (a TMP-n needs a tracker row in the
  same commit). Code your change makes unused is deleted in the same change.
- Files under 1,500 lines (tests under 2,000), split by subject; every report gives before and after line counts.
- Every new test fails on the base for the reason the contract names; say why per test. Build and test the way main
  runs box writers (core under Wine, as D-OWNERS did); no new folders on the PC.
- No artifacts. Never run `find`, `ls -R`, `grep -r`, `du` or `tree` from `/`, a whole drive or `/dev` / `/proc`.
- Words: the glossary; refusal sentences exactly as the contract quotes them.

### EDIT-DECL (Sonnet; about 5-15 min)

Read: sections 1.1 (E1, E2, E3), 2 (your rows), 3.1, 3.2, 5.1, 5.7 (the dump), 8 risk 7.
Build: `BoxValue`, `ValueEditor`, `SharedItem` in `core/action_registry.rs` (3.1), `pub box_values: &'static
[BoxValue]` on `ActionDeclaration`, not in `to_json` (the `modes` precedent, :87-90), so `actions.types` and the
golden table stay; each of the 27 kinds' `box_values` exactly as 3.2's table, every number's step, range and decimals
read from its form (`action_plugins/<dir>/<Name>Action.qml`). Tests: 5.1's three. Spec: 16 S67, S324.
Not yours: readers and writes (EDIT-VALUES, PC), the control box's values (declared in EDIT-VALUES, 3.11).

### EDIT-CORE (Opus; about 10-16 min, plus 5-8 min for the Used twice part, rough guess)

Read: sections 1.1 (E1, E4, E5), 2 (your rows in 2, 2.1, 2.2), 3.4 (New Mode...), 3.6, 3.7 (`boxes_using`), 5.2,
6.2 (all of it), 6.4 (the gates contract's lines in your `flow_layout.rs`), 7 step 1, 8 risks 2 and 4; contract G
2 (:68-69), 3.1 (:163-173), 5.1 (the `used_twice::tests` rows) at
`/srv/ai/z/projects/program-plugins/findings/s2-contract-G-logic-checker.md`.
Build, in this order:
1. **Commit 1, pure move** (`Spec: none (no behaviour change)`): `fn used_twice` (`health.rs:911-955`) to the new
   `core/health/used_twice.rs`, `mod used_twice;` beside `pub mod loops;` (:1101); `compute` (:1031, the call :1034)
   unchanged; every `core/health/tests.rs` test unchanged and passing.
2. **Commit 2** (`Spec: 01 S161, S275; 16 S264`; say in the commit that it changes built behaviour: Health's Used
   twice stops tagging keys, mouse buttons and motion, OSC and a Macro's joystick step, G-Q1 b and Q8 a, both
   answered by the user): `UsedTwice`, `outputs_in_use`, `used_twice_groups`, `counted_by_hint`, Health's
   `used_twice` from the groups with the same sentences (6.2's block); the Health golden's rows for those outputs go.
3. `claimed_ids` out of `dest_modules` (`output_devices.rs:198-226`), a pure move in its own commit, then the quick
   list's use (2.2, 3.6).
4. `LayoutInput.heights` and the row step (2.2): a band's row step is its tallest box plus the gap; the way in and a
   control box's out point stay at `BOX.h / 2`; list every `BOX.h` use with file:line in your report.
5. `core/usages/shared_items.rs` (`SharedRef`, `BoxUse`, `boxes_using`, 3.7) and `core/profile_model/box_mode.rs`
   (`make_mode_for_box`, 3.4: `add_mode` at the top, recorded through `note_made_mode`, the lead's pure move in
   `profile_model/flow_insert.rs`; until it is merged, code to its signature in 2.3).
Tests: 5.2, all rows. Not yours: hint 3 and `core/hints*` (G-CORE, Stage 3); the merge-only lines of 2.3.

### EDIT-SHARED, core part (Opus; about 10-16 min for the whole writer, the core part about half)

Read: sections 1.1 (E4), 2 (your rows), 3.7 (all), 3.8, 5.4 (the shared rows), 6.1 (all: the names are built in
your base), 8 risk 1; D-OWNERS' contract 7.1 ("CHANGED, the lead's seam").
Build: `core/flow_insert/shared_edit.rs`: `SharedEdit`, `SharedChange { before: OutsideState, after: OutsideState }`
and `impl OutsideOwners { pub fn edit_shared(&self, edit: &SharedEdit) -> Result<SharedChange, String> }` exactly as
3.7: a target through `targets_unsaved()` and `replace_target_unsaved`, a name through `LogicalDeviceRows::edit(|r|
r.set_user_label(..))` with the row read back before and after; each side names only the one item edited; tells
`OscServerSettingsChanged` for a target (`OscDevice::say`). `OutsideOwners::set` and `tell` stay private in
`outside.rs` (D-OWNERS'). `pub mod shared_edit;` beside `pub mod outside;` in `core/flow_insert.rs` and
`mod shared_edit;` in `flow_insert/tests/mod.rs` are merge-only lines for the lead: name them in your report. Tests
(`core/flow_insert/tests/shared_edit.rs`): a target's host and port changed in memory, `dirty()`, the restore of
`before` gives the list back in its order; a name changed and restored in place (input 2 of 3 stays second); a gone
target answers Ok(false)'s case as a refusal and changes nothing; `before` and `after` round-trip through
`OutsideState::to_json` / `from_json`. Spec: 16 S325; 09 S200.
Not yours: `ui/backends/flow_shared.rs` and `app/flow_editor_host/shared_world.rs` (EDIT-SHARED's PC part, coding to
your signature).
