# Study: Mode and Claim gates as boxes in the path (option A), 2026-12-25

Read-only code research by GATES-STUDY for the lead, on the installed leaders build
(`pf9/leaders` at `9a3278ce1`, worktree `E:/RustBuild/wt/pf9-leaders`). Nothing was built or
run; every line reference is to that commit. Points that were read but not traced to the end are
marked "unproven".

The user (2026-12-25), after dragging a binding's Mode and Claim gates away: "what I expect to
happen is this line to be broken, but it appears to work. I would like to make this to where I
can draw the connection and if the connection is broken, it doesnt work." Then: "go ahead and do
some code research on this to see what option a entails. I like this idea".

Option A: the path is control -> Mode -> Claim -> actions, joined by real leaders. Detaching any
of them stops the path there. The gates still show their state, can't be deleted, and their
leaders are drawn and detached like any other leader. Today's spec says the opposite: gates
"can't be deleted or given connections" (16 S72), so this needs the user's word on the spec
changes listed in section 5 before any code.

## 1. How gates exist today

**They are not in the profile's graph.** A gate is a chart item with no element of its own.
`flow/items.rs:20-48` defines `Gate { Mode, Claim }` with fixed columns 1 and 2 after the
control. A gate's id is made from its binding's start id: `<start>/mode` or `<start>/claim`
(`items.rs:117-120`). `is_drawn_only` (`items.rs:162-168`) marks gates and the inherited chip as
items that "can be selected and moved but not deleted, duplicated, edited or given connections".
The Delete key keeps them for that reason (`ui/flow_editor_window/edits.rs:347-353`).

**Their words are made fresh on every draw.** `binding_summary/gates.rs:1-7` says it directly:
"The gates are drawn, never saved". The Mode gate's state comes from the binding's mode and the
current mode, inheritance included (`gates.rs:119-136`). The Claim gate is left out when every
output on the path is an Xbox output. It reads "not claimed" when a Map to vJoy on the path sends
to a control its vJoy is not claimed for, and "claimed: <device>" otherwise
(`gates.rs:151-186`). It finds those outputs with `graph.reach` from the start (`gates.rs:160`).
The Pause gate exists only while the Run is paused (`gates.rs:100-117`). The chart reads all of
this through `gates_json` (`ui/flow_editor_window/chart.rs:484-501`).

**Their places are saved (S96).** A moved gate's place is saved on its binding as
`<place gate="mode|claim" x y>`. The place is measured from the control box's place, so the gates
follow their control (`flow/xml.rs:76-108`). It lives in the binding struct as
`Binding.gate_places` (`profile_xml/mod.rs:224-225`), is read at `profile_xml/read.rs:398` and
written at `profile_xml/write.rs:313`. A move is saved by `profile_model/flow_edit.rs:449-455`, and
a gate moved back to its column (`flow_layout::gate_home`) keeps no saved place. Layout puts each
gate at its control's drawn place plus its saved place (`flow_layout/arrange.rs:395-405`,
`624-646`). A control's block is three columns wide, the control and its two gates
(`flow_layout.rs:345-346`, `arrange.rs:647-653`). Before any compare, `flow/places.rs:16-35`
strips every `<place>`, so History and diffs never see a gate move.

**Central boxes are a gate drawn once for several paths (S70, S72).** The person makes one with
Make a Central Box. The choice is saved in the profile's `<flow-layout>` as
`<central-box id mode gate device? x y>`. It names the gate, not its paths, so a path added later
is drawn into it (`flow_layout/joined.rs:1-22`). The layout is `flow_layout/central.rs:1-30`: each
path enters at its own numbered point on the left and leaves at the same number on the right.
The chart takes each joined gate out of its binding's `gate_places` (`chart.rs:705-721`).
`central_json.rs` builds the pieces and each path's `through` list, and QML draws the path pieces
with `qml/flow_central.js` (`outOf` at line 50).

**The zoomed-out "Mode · Claim" chip (S102).** Below 60% zoom, `qml/flow_cull.js:180-188` folds a
path's gates into one chip. The chip runs from the first gate's x to the last gate's right edge,
at the first gate's y, and selecting or moving it acts on its first gate. Side finding (unproven,
not run): the width `last.x + w - first.x` goes negative when the Claim gate has been moved more
than one box-width left of the Mode gate.

**Why moving a gate leaves a stub.** Nothing joins the control to its gates. Each gate draws a
short line of its own, the `flowGateLeg` Rectangle in `qml/FlowGate.qml:63-75`. That line is
level with the gate's own middle and runs from `legX` (the right edge of the control box, or of the
gate before it; `flow_cull.js:150-200`) to the gate's left edge. It is drawn only while
`legX < gate.x`. If a gate is moved down, the line stays level with the gate and floats free of
the control box. If a gate is moved left of the control, the line disappears. The control's real
leaders to its first boxes are drawn from the last gate's right edge (`flow_cull.js:113-126`,
`qml/flow_leaders.js:53-67`), so they follow the gates. The links into the gates, though, are
pictures only.

## 2. How the Run walks a path today, and where mode and claim are enforced

**The Run follows only the start's `<connect>` children.** A binding start is a node in
`FlowGraph`, and its one point `out` holds its connections (`flow/graph.rs:76-117`; the whole
profile at `flow/of_profile.rs:13`). The Run's table is built in `wiring/graph/build.rs:101-140`.
A start's links come from `graph.out(&start.start, OUT)` (`build.rs:425-436`). The gates are not
in that graph, so moving them cannot change anything: this is why the user's binding still ran.

**The mode check is a lookup by mode.** `wiring/runtime.rs:257-286` files every start's callback
under its binding's mode (`start.mode`, the `<input><mode>` in the profile). A child mode copies
in its parent's lists unless it has its own list for that control. When an event arrives, it is
stamped with the current mode and only that mode's list runs (`dispatch.rs:282-288` and the
`lookup` table; mode changes are applied at `dispatch.rs:108-160`). When a binding of another
mode does not run, the reason is `Reason::AnotherMode` (`wiring/path_record.rs:130-133`).

**Claims are checked outside the wiring, in two places.** The input thread's gate drops an
unclaimed input before it reaches the wiring (`modules/gate.rs:1-3`). Each vJoy output is checked
in its output module (`path_record.rs:101-113`: "The input gate runs before the wiring, so every
input the wiring takes has passed it"). The Claim gate on the chart only reports those checks. It
stops nothing itself.

**Stopping a walk early already has a model.** `FlowGraph::passing_nothing_on`
(`graph.rs:129-134`, header `graph.rs:15-18`) makes `reach` stop at a box while `held` and
`covered_by` (what the file keeps, History and the Library tree) still go past it
(`graph.rs:220-262`). The Run uses it for boxes of a kind it doesn't know (`build.rs:120-135`).
A cut gate link needs exactly this split: the Run stops, but the boxes stay in the file with
their binding.

## 3. What option A needs, owner by owner

**Data (recommended: the gates stay drawn, the break is saved).** One option is to make the gates
real stored boxes (`<action>` nodes with `<connect>`s). That would push them into the Action
Library, the fit checks, the depth layout, Save as Flow, Compare, search and usages. It also
breaks the Claim rule: S71 and the Xbox rule say an Xbox-only path has no Claim gate, so a stored
Claim box would have to appear and disappear as outputs change. The smaller design keeps the
gates drawn from the profile as today and saves only what the person did to the leaders between
them. One new binding child does this, for example
`<gate-leader into="mode|claim" detached="1"><look .../></gate-leader>`. The `detached` part is
behaviour: it is compared, so it makes a History entry, as S97/S366 already say for attaching and
detaching. The `<look>` part is layout and is stripped, as connections' looks are. The struct
gets a new field next to `gate_places` (`profile_xml/mod.rs:224`), read and written beside it
(`read.rs:398`, `write.rs:313`, `flow/xml.rs:76-108`). `places.rs:16-35` must strip the new
`<look>`. Every place that builds a `Binding` needs the default "whole" value:
`app/src/scripts.rs:583`, `core/src/bound_unclaimed.rs:205`, `converter/convert.rs:205`,
`profile_model/flow_edit.rs:69`, and the test helper `library_contents/canon.rs:546`. A binding
with no such child is whole, so every way of making a binding (Device Bindings, `bindings.add`,
plugin commands, auto mapping, a free control box's first connection, the converter) is
connected by default and writes nothing new. Gate leaders get ids made from their binding, such
as `<start>/into-mode`; a `/` can never clash with a connection id (`items.rs:12-15`).

**The Run.** The one owner is `FlowGraph::of` (`flow/of_profile.rs`). A start whose gate leader
is detached is added to `passing_nothing_on`, and the graph answers one new question (for example
`fn gate_cut(start) -> Option<Gate>`). `wiring/graph/build.rs:431-435` then builds no links for a
cut start. Its boxes become "reached by no binding" and are left out of the Run, as the
`RunBox.left_out` comment already describes (`wiring/graph.rs:50-53`). `path_record.rs:128-156`
gets a reason such as `GateDetached { gate }`, worded for example "not run: the leader into its
Claim gate is detached". `binding_summary::holding_gate`, used by `central_json.rs:338-340`, maps
that reason to its gate so the lights put it there (`lights.rs:236-246`, S109).

Two details need care (unproven until tested). First, `claim_gate` finds outputs with `reach`
(`gates.rs:160`), so a cut path would lose its outputs and show the wrong claim. It should walk
the way `covered_by` does. Second, inheritance replaces a parent's binding when the child mode
"has bindings" for the control (`gates.rs:141-149`, `runtime.rs:276-286`). A cut child binding
should still count as the child's own (question 5).

**Leaders (CORE's model).** A leader end is a box or start plus a point, or a free point
(`flow/leader.rs:183-195`). A loose leader is layout in `<leaders>` and is "never seen by the
graph, the Run, the fit checks" (`leader.rs:3-6`). A gate can be a leader end without changing
those types. The UI already counts gate ids as drawn (`chart.rs:716-717`), and `chart_leaders`
shows a loose leader whose box ends are drawn (`leaders.rs:544-566`). The model calls in
`profile_model/leader_edit.rs` need a gate-leader branch for detach, reconnect, draw, look and
spines, each a Wiring step refused while the profile runs (`ui/flow_editor_window/leaders.rs:10-14`,
S92). Three rules replace the fit check for gate leaders:

- a control's leader can go only into its own Mode gate;
- a Mode gate's leader can go only into its own Claim gate;
- a draw from the Claim gate's out point (or the Mode gate's, when the path has no Claim gate) is
  an ordinary connection from the start, so `check_connection` (`flow_edit.rs:514-552`) is
  unchanged.

Today a gate end is refused only by accident, with "No box is named ..." (`leaders.rs:247-249`,
`353-357`). It needs real words, for example "A control's leader goes into its own Mode gate."

**Editor and canvas.** `chart.rs` adds the gate leaders (with `detached` and look) to `leaders`,
and gives each gate an in point and an out point. `flow_cull.js gatesOf` drops `legX`, and
`FlowGate.qml:63-75` drops the leg. `flow_hit.js` gives gates in and out points
(`outPoints`/`inPointAt`, lines 29-130, cover boxes and starts only today). `flow_leaders.js
outPointOf` keeps starting a start's leaders at the last gate. `flow_drag.js` lets a press on a
gate's points draw, detach or reconnect (today a gate press only selects or moves it,
`flow_drag.js:343-356`). The right-click menu keeps Make a Central Box, Open Module Setup and
Split into Gates, and Reconnect applies to a gate leader's free end. A press on the control's out
point while its Mode leader is whole should take that leader's end, because a control has only
one leader (question 3).

**Layout.** The gates keep their columns (`GATES = 2`, `arrange.rs:299`). Gate leaders are not
laid out; they follow their ends, as S364 says for all leaders. S99 rows, Arrange, Tidy (gates go
home: `flow_layout.rs:520-530`) and S369/L16 row joining are unchanged, because the gates are
still not graph nodes and box depth still counts from the start. This is another reason against
stored gate boxes, which would shift every depth by two.

**Central boxes.** Each path keeps its own gate leaders, drawn into and out of its numbered
point. A cut path's line stops short of its number, and the gate's top line already shows a path
that differs ("4 · not active", S72), so it could show "4 · not connected". Make a Central Box,
Split into Gates and Delete leave cuts alone, because the cuts live on the binding.
`central_json.rs` and `flow_central.js` need the per-path cut.

**Zoomed-out chip.** Today the chip covers both gates as if they sat side by side. Once the gate
leaders can be moved, broken and drawn, the chip should fold only while both gates are at home
and both leaders are whole. Otherwise each gate shrinks to its own small chip, as a box does
(question 6).

**Undo, History and compare (S97).** Detach and reconnect are Wiring steps on the one Undo list
(the existing `leader_edit` path). The `detached` part is not stripped, so History, `profile.diff`
and Compare report it, and History's input shape (`history_profile/reached.rs`) sees the changed
binding element. The History wording for it is unproven.

**Carry paths.** The new child sits on `<binding>`, next to `<place gate>`, so it should travel
wherever gate places travel today: profile Export, a Device Library configuration, Swap backup
(`test/behaviour/test_library_swap_backup_places.py`), Restore and Device Packs (unproven: Device
Pack apply works on whole profile documents, `device_pack/apply.rs:598-600`). Save as Flow and
Insert Flow carry no control, so they carry no gates and change no cut. Save as Flow's words
"Button 3's Claim" (`make_flow.rs:307-320`) are unchanged.

**Converter (frozen).** The only impact is the new field's default at `converter/convert.rs:205`.
Converted bindings are whole.

**Other readers.** Health's "Unfinished and loose parts" check (04 S111, commit `513412ae1`)
should name a cut binding. The row hover picture (`ui/binding_pages/control_layout/hover.rs:84`,
`148`) should draw the break. `bindings.get`, `binding.explain` and the `flowEditor.leader.*`
actions (13 S161, 16 S367) should accept and report gate leaders. Help
(`qml/help/binding_flow_editor.js`) and the glossary need updating.

**Tests that pin today's rule.** These must change with the spec, not before it:

- `flow/items.rs:178-185` (`is_drawn_only("s1/mode")`);
- `ui/flow_editor_window/tests_items.rs`
  (`delete_on_a_selection_with_a_gate_keeps_the_gate`, which stays, and the gate move tests);
- `test/qml/gremlin_style/tst_flow_chart_marks.qml:154`
  (`test_each_gate_has_a_line_into_it`, which asserts the leg) and `:168`
  (`test_the_connection_from_a_control_leaves_the_last_gate`);
- `tst_flow_central_gates.qml:307` (`test_a_connection_begins_at_the_last_gate_it_passes`);
- `tst_flow_canvas.qml:444` (`test_a_gate_takes_a_click_selection_and_a_drag_moves_it`);
- `tst_flow_lane_words.qml:855` (the folded chip);
- `tst_binding_hover_picture.qml:54`, `:64`;
- the behaviour tests `test_flow_central_gates.py`, `test_flow_central_select.py`,
  `test_trial9_editor_line.py` and `test_trial9_stage1_fixes.py`.

Nothing greps for the phrase "can't be given connections" outside the spec and `items.rs:163`.

## 4. Open design questions (recommended answer first)

1. **Saved form.** a) The gates stay drawn and the binding saves which gate leader is detached,
   plus each gate leader's look (recommended: small, keeps the Xbox rule, no layout change).
   b) The gates become stored boxes with real connections.
2. **What a detached gate leader looks like.** a) Like every other leader: it becomes loose, its
   free end lands where it was dropped, and it can be reconnected or deleted. Deleting it leaves
   the path broken until a new leader is drawn (recommended: "like any other"). b) The line
   disappears and the gate shows an empty in point marked "not connected".
3. **What a control's out point does when its Mode leader is whole.** a) It takes that leader's
   end (drag to detach). New leaders to boxes are drawn from the last gate's out point
   (recommended). b) A press there is refused with words.
4. **Whether a person can draw a control straight to a box, skipping the gates.** a) No: refused
   with "A path goes through its Mode and Claim gates." (recommended). b) Yes, and the gates are
   drawn inline anyway.
5. **A cut binding in a child mode.** a) It still counts as the child's own binding, so the
   parent's binding is not used and nothing runs (recommended: a cut never brings another binding
   into play). b) The parent's inherited binding runs instead.
6. **The zoomed-out chip.** a) Fold to "Mode · Claim" only while both gates are at home and both
   leaders are whole; otherwise each gate is its own small chip, and a cut shows as a break
   (recommended). b) Always fold, and draw a red mark on the chip when cut.
7. **A path that becomes Xbox-only while its leader into Claim is detached.** a) The Claim gate is
   no longer drawn, so its cut is not used while it is gone; the cut comes back if a vJoy output
   returns (recommended: what you see is what runs, one owner). b) An edit that removes the Claim
   gate also clears its cut (needs every output edit to know about it).
8. **A binding moved to another mode, or a mode renamed.** a) Cuts and gate looks travel with the
   binding, unchanged; only the Mode gate's words change (recommended). b) Moving a binding
   reconnects its gates.
9. **The Pause gate.** a) It stays a status drawing in the line, with no leaders of its own, drawn
   only while paused (recommended). b) Give it leaders too.
10. **Whether Claim and Mode stop anything themselves.** a) No: they keep reporting. Mode is still
    enforced by the mode lookup, and claims by the input gate and the output modules (recommended:
    no behaviour change beyond the leaders). b) A "not claimed" Claim gate stops the whole path
    (a new behaviour that would block an Xbox or OSC output beside an unclaimed vJoy one).
11. **Health and rows.** a) Health's "Unfinished and loose parts" names a cut binding ("Button 3:
    the leader into its Claim gate is detached.") and the row shows its red mark (recommended).
    b) The editor only.

## 5. Spec statements this changes (needs the user's word first)

The statements affected are 16 S70 (the path is joined by leaders), S72 (drop "given
connections", keep "can't be deleted"), S68 (no legs), S96/S97 (the cut is behaviour, the gate
leader's look is layout), S102 (the chip), S109 (the new reason words), S364/S366/S367/S368 (gate
leaders are leaders), 04 S111 (Health), 13 S161 (editor actions), and 06 S196 (`binding.explain`).
S99 and S369 need no change.

## 6. Build split (rough guesses, no timing rows for a feature this size)

The lead writes the contract first: field name and type, the XML element, gate leader ids, the
`FlowGraph` query, the new `Reason`, refusal words, and the chart JSON for gate points and
leaders. After that the writers can work in parallel without cargo, as the Rust batch rule says.

| Writer | Files | Job | Order | Rough size |
|---|---|---|---|---|
| CORE-DATA | `profile_xml/{mod,read,write}.rs`, `flow/{xml,places,items}.rs`, the 5 `Binding {..}` sites | saved form, strip rule, ids | first, to the contract | ~200 lines + ~150 tests |
| CORE-RUN | `flow/of_profile.rs`, `flow/graph.rs`, `wiring/graph/build.rs`, `wiring/path_record.rs`, `binding_summary/{gates,mod}.rs` | cut stops the Run, the reason, the claim walk | parallel with CORE-DATA | ~200 + ~200 tests |
| CORE-MODEL | `profile_model/leader_edit.rs` (+ undo tests) | detach, reconnect, draw, look on gate leaders; refusals | parallel | ~300 + ~250 tests |
| UI-RUST | `ui/flow_editor_window/{leaders,chart,central_json,lights}.rs`, `binding_pages/control_layout/hover.rs` | chart JSON, editor calls | parallel to the contract | ~350 + ~300 tests |
| QML | `qml/{flow_cull,flow_leaders,flow_hit,flow_drag,flow_central}.js`, `FlowGate.qml` | draw, hit areas, drags, chip | parallel to the JSON contract | ~400 + ~250 QML tests |
| HEALTH-API | `doctor_profile`, control API `bindings.get`, `qml/flow_actions.js` | Health line, API fields | after CORE-RUN's names | ~150 |
| TESTS-E2E | `test/behaviour/` (new + the 4 listed) | cut, press, nothing; reconnect, runs; History; Undo | parallel | ~250 |
| DOCS | spec 16/04/13/06, map sections, Help, glossary | section 5 | first (spec with the user's answers) | ~15 statements |

Time quoted from `claude/timings.md` "Agent fix / feature / docs" is 3-8 min per agent and about
10 min for a batch of parallel agents. These parts are larger than that kind's rows, so a rough
guess is 15-30 min per writer. One batch build, the full suites (8-10 min per the "Full test run +
lint" row) and the picture compare follow. The rough guess end to end is 1.5-3 h after the
user's answers.
