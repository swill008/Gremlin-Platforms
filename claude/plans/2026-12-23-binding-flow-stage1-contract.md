# Build contract: BINDING-FLOW Stage 1

Written by the architect (Opus) on 2026-12-23, 17:25-17:52, for to-do 249: the user said "go" to Stage 1 at 17:20,
and the contract comes first. Reviewed 17:52-18:12 (the PC's Opus review, `CONTRACT-REVIEW.md`; the lead's own check
17:53-17:56; the helper box's three-part review, job 26, 17:58-18:06) and corrected by CONTRACT-FIX (Opus) from 18:13
(its report, `CONTRACT-FIX.md` in the same scratch folder, lists every finding and what was done with it), confirmed
18:44-18:58 (`CONTRACT-CONFIRM.md`) and corrected again by CONTRACT-FIX2 (Opus) from 19:00 (`CONTRACT-FIX2.md`: the
confirm's 16 items and the owners of the lead's fixture list, `FIXTURE-LIST.md`), then by CONTRACT-FIX3 (Sonnet) from 19:46 (`CONTRACT-FIX3.md`: the second confirm's open items and the lead's decisions on the wave 0 reports and the wave 1 questions). Stage 1 is R1-R16 and R23 of the design: connections in the profile (format 17), the
action registry, the engine, the one Undo list, the Binding Flow Editor with its live layer and docked Plain actions,
the small paths on the binding pages and the ways in, the control API, the one-time converter and its window, and the
removal of the tree editor and the Reference action. Stage 2 (Action Library window, flows) and stage 3 (Preview,
hints) are not in it.

Behaviour comes only from the approved spec: page 16 (`claude/program-map/16-binding-flow.md`, the statements tagged
"stage 1") and the stage 1 statements of pages 01, 04, 05, 06, 08, 09, 10, 13, 15 and `claude/glossary.md` (search
"BINDING-FLOW stage 1"). Where a decision in a page's section 12 and a statement disagree, the decision wins. Sources
read for this contract: the design `claude/plans/2026-12-23-binding-flow.md` (sections 4-6, 12), the code map
`claude/plans/2026-12-23-binding-flow-code-map.md`, and six read-only scout reports made on this tree at 17:19-17:29
(scratch: `E:\Claude\claude\s\386170182178\scratchpad\stage1\SCOUT-{MODEL,ENGINE,REGISTRY,EDITOR,PAGES,CONVERTER}.md`;
every fact this contract needs from them is copied here, so the scratch copies can go). Models for the form:
`2026-12-23-tour-build-contract.md` and `2026-12-22-future-contract.md`.

This file fixes the waves, the shared names and data shapes, one owner per file, the tests, the merge plan and the
open questions. Where the spec is silent the contract picks the smallest reading and lists it in section 12 for the
user; the spec is not changed by this file. A group that needs a file another group owns asks the lead and does not
edit it. A group that finds a name here wrong tells the lead, who changes this file for every group.

Paths: `N` = `native/crates`; `core/`, `actions/`, `app/`, `ui/` = `N/<crate>/src/`; `qml/`, `action_plugins/`, `test/`
and `tools/` are at the repository root. A crate's integration tests, its test data outside `src/` and its build
script are at the crate root and are always written in full: `N/actions/tests/...`, `N/actions/testdata/...`,
`N/app/tests/...`, `N/core/tests/...`, `N/ui/build.rs`. Line counts are this tree's (`wc -l`, 2026-12-23).

Ownership of tests: a group that owns a program file also owns that file's own test files and test data
(`<file>/tests.rs`, `<file>/tests/`, `<file>/*_tests.rs`, `<file>/testdata/`) unless another group is named for them.
Test files whose program file no group changes are listed by owner in section 4.5.

## 1. Rules for every group

These come from `.claude/CLAUDE.md` and the memory rules; they go into every brief.

- Never run `find /`, `find /c` or any `find`, `ls -R`, `grep -r`, `du` or `tree` from `/`, `/dev`, `/proc`,
  `/cygdrive` or a whole drive: it blue-screens this PC through vJoy. Search named folders, preferably with the Grep
  and Glob tools.
- Change control: behaviour is the spec. A group that finds the spec silent or wrong stops that piece and tells the
  lead; it never changes a spec statement. Where today's code differs from the spec, that is the gap the group fixes,
  starting with a failing test.
- No cargo. Groups write code and tests and commit on their own branch. The lead builds in batches (section 9).
  Python guard tests under `test/unit/` may be run with the Poetry Python:
  `C:/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe`.
  For every new test the report says why it fails on today's code.
- One owner per job; pieces declare themselves (no hard-coded list of action kinds: every per-kind fact comes from the
  registry, section 3.4). Code made unused by a change is deleted in that change.
- Unreleased program: no legacy reader, shim or "keep the old behaviour" path. The only reader of the old layout is the
  one-time converter (section 8).
- Temporary code: none expected. If a group needs one, it stops and asks the lead; an approved one gets a
  `TEMP (TMP-n): removed at <stage or trigger>` comment and an entry in `claude/plans/rust-port-temporary-code.md`
  (the highest number there is TMP-1242; the lead gives the next one).
- One-time code: the converter only, as OT-8 (section 8).
- Files stay under 1,500 lines (tests under 2,000), split by subject; a split is a pure move in its own commit. Each
  report gives the line count of every changed file before and after. Near the limit now (this tree, after the splits
  made before wave 0): `core/output.rs` 1472, `N/app/tests/window_audit.rs` 1398, `app/profile_host.rs` 1356,
  `core/stores.rs` 1341, `core/osc_files.rs` 1306, `qml/OscPage.qml` 1263,
  `core/profile_model/library_ops.rs` 1206, `qml/ControlTree.qml` 1202, `actions/macro_action.rs` 1156,
  `ui/binding_pages/hardware_layout.rs` 1155, `app/shell/program.rs` 1151, `core/health.rs` 1146. New code goes into new
  files beside them.
- Words: the glossary. "Select / clear / checkbox", never tick. "The profile is running", never "Run" as a state. On
  screen a line between boxes is a **connection**; in code every new type carries a qualifier (`BoxConnection`), never
  the bare word `Connection` (it is taken: `N/os_win/src/pipe.rs:486`, `app/program_bus.rs:61`).
- Every program-code commit has `Spec: <page> <S refs>` (from the group's block in section 4) and ends with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- The program map is owned by the MAP group (wave 3): each group writes, in its report, the map lines its files need
  (section 2 file rows, section 3 owns, section 10 gaps closed or opened, section 11 test names per S number), and MAP
  applies them. This keeps "each agent adds its own entries" without many hands on one page.
- Live output: every shell command is piped:
  `PYTHONUNBUFFERED=1 <command> 2>&1 | python E:/RustBuild/wt/act-stage2/tools/agent_log.py <GROUP>`, pytest with `-v`.
- Every run of program code (a probe too) uses a temporary USERPROFILE with its data paths repointed and checked, never
  `C:\Users\Stacie\Gremlin Platforms`. Tests that touch a window assert the Qt platform is offscreen first. Real ports
  refuse by default (`real_mode::refused()`); the Recycle Bin and File Explorer are ports with fakes in tests.
- No artifacts, no push, no install, no version bump. C: is for Windows only: worktrees and build folders are on E:.
- Report: start and end clock time, files created, changed and deleted (with line counts), tests added and why each
  fails today, the map lines, anything left over, and any name in this contract that did not fit.

## 2. Order

Waves follow what each group must read as real code. Inside a wave every group starts at once (cap 20 agents while no
heavy build runs). The lead makes each worktree by hand, on E:, from the integration branch after the previous wave is
merged:

```
git worktree add E:\RustBuild\wt\bf-<group> -b bf/<group> bf/stage1
```

`bf/stage1` is cut from mem/tools at the commit that holds this contract. The commit that tracked it (18e6efa91) also
added its line to `claude/plans/README.md` (the lead's, as `test/unit/test_docs_index_covers_files.py` fails without
it; MAP owns that README only in wave 3); the lead's later commits of this file keep that line current. Worktrees are
removed once merged.

| Wave | Groups (count) | Needs from the wave before |
|---|---|---|
| 0, foundations | REG, FLOW, FORMAT, UNDO, TESTKIT, HELP (6) | this contract only. Inside the wave, FORMAT codes against FLOW's types (`Place`, `BoxConnection`) and FLOW against REG's `WAIT`, as names in section 3; the merge order (section 9) puts REG and FLOW first |
| 1, engine, model, layout, converter core, core readers | ENGINE, RECORD, COND, TIMED, SHAPES, LEAVES, WAIT, EDIT, DRAFT, LOAD, LAYOUT, CONVERT, SUMMARY, READERS, HEALTH, HISTORY, PACK, LIBRARY (18) | wave 0 merged: the registry and the declarations, `core::flow` (types, XML helpers, graph, places), the format 17 types and reader/writer, `Refusal`, the Undo list type and `record_step`, the test builders |
| 2, editor and live layer, control API, forms, pages and ways in, converter window | EDBACK, EDFRAME, EDCANVAS, CONTROLBOX, API, APPREAD, FORMS-A, FORMS-B, FORMS-QML, SHELL, ROWS-QML, ROWS-RUST, ROWS-BRIDGE, PAGEBACK, CONVWIN, OSC (16), and the test writers E2E, CARRY, PINS (3) | wave 1 merged: the model's operations and drafts, the engine and reason record, the layout, the summary's small paths and gates, the converter's API, every core reader switched, the core tree editor (`core/action_tree.rs`) deleted, the OSC file's row forms (the core and actions crates complete, checkpoint B), and the converted test data committed |
| 3, removal, fixtures, guards, map | REMOVE, FIXTURES, GUARDS, MAP (4) | wave 2 merged: no Rust file refers to the tree editor or the Reference action any more (checkpoint C); the QML files of the tree editor are left for REMOVE; the converter built once by the lead (it converts the test data) |

Then one build, the full suites, the window audit, the end-to-end run and the picture compare (section 9). Waves 0-3
have 47 writer groups; read-only reviews and fixers come on top (section 11).

Files that pass from one wave's owner to a later one (each block in section 4 says so too; the earlier owner leaves
the file as merged and the later owner starts from that):

| File | Earlier owner (wave) | Later owner (wave) |
|---|---|---|
| `actions/tempo.rs`, `actions/tempo/test_util.rs` (the pure move 84757a879, made before wave 0) | REG (0) | TIMED (1) |
| `actions/validity.rs`, `actions/validity/tests.rs` (the pure move b61d36338, made before wave 0) | REG (0) | LEAVES (1) |
| `actions/wait.rs` | REG (0, the declaration) | WAIT (1, the run object) |
| the 20 kind files a wave 1 group changes (`condition.rs` COND; `tempo.rs`, `double_tap.rs`, `smart_toggle.rs` TIMED; `chain.rs`, `hat_buttons.rs`, `axis_delta.rs`, `split_axis.rs`, `merge_axis.rs`, `dual_axis_deadzone.rs`, `response_curve.rs`, `axis_sensitivity.rs` SHAPES; `pause_resume.rs`, `load_profile.rs`, `change_mode.rs`, `map_to_keyboard.rs`, `play_sound.rs`, `run_command.rs`, `send_osc.rs`, `text_to_speech.rs` LEAVES) | REG (0, `declaration()`) | that group (1): keep REG's `declaration()` and report any fact changed |
| `N/actions/tests/registry.rs` | REG (0) | GUARDS (3) |
| `test/golden_files/README.md` | REG (0, the `action_registry.json` line) | LEAVES (1, the `plugin_table_expected.json` line out) |
| `core/profile_model/load.rs` | UNDO (0, lines 184-200, the edit lock) | LOAD (1, the rest) |
| `core/wiring/tests.rs` | TESTKIT (0, the helpers) | ENGINE (1, its `mod` lines and the rest) |
| `core/flow.rs` | FLOW (0) | the lead adds FORMAT's `mod of_profile;` at FORMAT's merge (3.15) |
| `test/unit/test_scroll_bars_and_growing_text_qml.py` | PINS (2, the `_KNOWN_UNFIXED` counts of the QML files wave 2 changes and the new QML) | REMOVE (3, the entries of the files it deletes out) |

The switch has no bridge (decision A: "switched in one batch, no bridge"). So from the moment FORMAT and TESTKIT are
merged, the crates compile again only when every group that reads the old shapes is merged: the core and actions
crates at the end of wave 1 (checkpoint B), the Qt crates at the end of wave 2 (checkpoint C). Section 9 says how the
compile checks work in between.

## 3. The shared contract

Every group codes against these names as if they exist. Field and function names are exact; private helpers are the
owner's choice.

### 3.1 The profile file, version 17

`<profile version="17">`. Modes, settings, scripts and devices are as today. What changes is how a binding holds its
boxes:

```xml
<profile version="17">
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="9f36fc0b-e362-5169-bd56-084a6cf1db8e">
                <behavior>button</behavior>
                <virtual-button>(as today, only when Treat as needs it)</virtual-button>
                <note>Fire</note>
                <place x="40" y="120"/>
                <connect id="0b7e…" to="f5380bc0-e5c4-525a-a2af-657080a53ac5"/>
                <connect id="5c21…" to="1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112"/>
            </binding>
            <action-name>Trigger</action-name>
        </input>
    </inputs>
    <library>
        <action id="1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112" type="tempo">
            <property type="…"><name>…</name><value>…</value></property>
            <place x="220" y="120"/>
            <connect id="77aa…" point="short" to="…"/>
            <connect id="91c0…" point="long" to="…"/>
        </action>
        <action id="…" type="map-to-vjoy">
            <property …/>
            <lane mode="Combat" binding="9f36fc0b-…"/>
        </action>
    </library>
    …
</profile>
```

- `<binding id>` is a binding start: the control's box (16 S70, S85). It replaces `<action-configuration>` and the
  `root` action. Children, in this order: `<behavior>` (Treat as), `<virtual-button>` (optional, as today),
  `<note>` (optional, the Note; was the Root's `action-label`), `<place>` (optional), then its `<connect>`s. The binding may carry the attribute `plugin-command="<plugin id>:<command id>"` (15 S10: the link of a binding made from a plugin; it was a property of the old root action; **pending the user's question 20 a)**; `actions/gmap_write/root.rs`, which LEAVES deletes, carried it into `.gmap` files, and where PACK writes it then is part of question 20). A start has
  one point, `out`, so its `<connect>` has no `point` attribute. A converted file keeps the old Root's id as the
  start's id. Each input keeps its starts in order: a start's place among them is its `BindingId.n` (from 1) and is
  what `bindings.move {id, to}` changes (question 2 in section 12). A start with no `<connect>` and no box whose
  `<lane binding>` names it is not written (04 S68); its Treat as and Note go with it. An `<input>` left with no start
  is not written either (as today).
- `<action id type>` is a box. Its settings are exactly today's children (`<property>`, a Condition's `<condition>`,
  and so on). Three kinds of children are not settings: `<place>`, `<connect>` and `<lane>`. They come after the
  settings, in that order.
- `<place x y>`: integers in chart units, written only once the box was moved or tidied (16 S96).
- `<connect id point to>`: one connection leaving that box from `point` to the box `to`. `point` is written for every
  box (a box with one point writes `point="out"`). The order of the connections on one point is their order in the
  file (16 S19, S20): the writer writes them grouped by point in the kind's point order, lowest number first, so the
  numbers have no gaps and need no attribute. Ids are uuid text from the model's id source.
- `<lane mode binding?>`: written on a box no connection reaches (04 S14): the mode lane it sits in, and the start it
  belongs to when it came from a binding (a box after a deleted box keeps its binding). The model adds it when the last
  connection into a box goes and removes it when a connection reaches it again, unless nothing else would hold the box
  then (a connection back into a parked box from what only that box reaches, a loop through its Wait box, 16 S24): such
  a box keeps its lane although a connection reaches it. A lane box (any box with a `<lane>`, with or without a
  binding) heads its part of the chart and holds what it reaches: the one "still covered" rule is
  `FlowGraph::held` (every start and every lane box, and what they reach). A mode rename changes it; a mode delete
  takes the box with the mode's inputs (04 S46).
- A box of a kind this program doesn't know keeps every child as read, `<connect>` and `<place>` included, and is
  written back unchanged (16 S5). Its connections are kept but carry nothing (its run object is `UnknownAction`).
- Reading: version 17 only. Versions 14, 15 and 16, and any file of no version that holds an old list (an
  `<action-configuration>`, a `<root-action>`, an `<action-id>` inside an `<action>`), are the old layout: the reader
  returns `GremlinError::OldLayout` (3.2). Any other version: "This profile is of version N; only version 17 can be
  read." (04 S25). The shape test is one function, `profile_xml::is_old_layout(root: &Element) -> bool` (FORMAT,
  3.2); the converter's detection and every reader's old-layout answer call it (16 S279: by shape, not by number).
- Device Packs, Library configurations, recovery copies and History snapshots carry `<input>` and `<action>` blocks,
  so boxes, connections and places travel in them with no change of their own; the `.gmap` format number goes from 2
  to 3 (`GMAP_VERSION`, 08 S55). A pack is the old layout when its profile part has the old shape
  (`is_old_layout`), whatever its number (a pack with no number counts as 1, `core/stores.rs:893-900`); a pack of
  number 1 or 2 with no old list in it (no bindings) is read as it is. A pack newer than 3 is refused as today.
- The Chain's number of steps is a setting (16 S23): `<property type="int"><name>steps</name><value>1</value></property>`,
  at least 1; a new box has 1, as today's template has one `chain-0` (a detail decided here). Its points are "1".."n".
  The converter writes `steps` from the old `chain-N` children (`chain-0` becomes point "1", empty ones counted).
  Hat as Buttons keeps its `button-count` (4 or 8); its points are the compass names of 3.4 and "Center".
- The Condition's mode test is one more `<condition>` (16 S41):

```xml
<condition>
    <property type="string"><name>condition-type</name><value>current_mode</value></property>
    <modes><mode>Default</mode><mode>Combat</mode></modes>
</condition>
```

- The Wait box (16 S29-S32): `<action type="wait">` with `wait-ms` (int, at least 10, new boxes 200), `repeat-mode`
  (string `hold`, `count` or `toggle`, Macro's words; new boxes `hold`) and `repeat-count` (int, at least 1, new boxes
  2), plus the shared `action-label` and `activation-mode` properties as every action has.

### 3.2 Rust types of the file (FORMAT, `core/profile_xml/`)

`core/profile_xml.rs` was split before wave 0 (f23688c6c, a pure move) into `core/profile_xml/{mod.rs (the types and Element),
read.rs, write.rs, tests.rs}` with the same public paths, then changed:

```rust
pub const CURRENT_VERSION: u32 = 17;
pub const READABLE_VERSIONS: [u32; 1] = [17];

/// One binding start of an input (`<binding>`): the control's box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub id: String,
    pub behavior: String,
    pub virtual_button: Option<Element>,
    pub note: String,
    pub plugin_command: Option<String>, // the `plugin-command` attribute (15 S10); pending the user's question 20 a)
    pub place: Option<crate::flow::Place>,
    pub connections: Vec<crate::flow::BoxConnection>, // point "out", in order; `from` is `id`
}
```

`plugin_command` is pending the user's question 20 a): FORMAT's reader and writer keep the attribute as read, and the lead adds the field to the merged wave 0 code as a follow-up if it is not there; CONVERT moves the old root action's `plugin-command` property onto the start (3.13); API and the plugin Applier write it on the start (`app/binding_builder.rs`, `app/plugin_host/apply.rs`); READERS' `core/search_index/profile_rows.rs` reads it from the start.

`Input`, `Profile`, `Mode`, `Device` keep their fields (`Input.bindings: Vec<Binding>`; `Profile.library:
Vec<Element>` holds the boxes). `root_action` is gone. The reader and writer of a start's `<connect>` children are
FLOW's `flow::xml::connections_of` and `flow::xml::add_connection` (3.3), never FORMAT's own code.

```rust
// core/profile_xml/read.rs
/// ONE-TIME (OT-8): the old layout's shape (16 S279): an `<action-configuration>`, a `<root-action>`, or an
/// `<action-id>` inside an `<action>`, anywhere under `root`. The converter and every old-layout answer use it.
pub fn is_old_layout(root: &Element) -> bool;
```

FORMAT also creates `core/flow/of_profile.rs` with `impl FlowGraph { pub fn of(profile: &Profile) -> Self }`, which
gathers each input's starts (`StartRef` with its `n`) and connections and the library's boxes and calls FLOW's
`FlowGraph::from_parts` (3.3); its `mod of_profile;` line in `core/flow.rs` is merge-only (3.15).

In `core/error.rs` (FORMAT owns the one variant):

```rust
/// ONE-TIME (OT-8): a file in the layout before the Binding Flow Editor (16 S303-S305): its text is always
/// "This file uses the old layout. Update it to open it."
#[error("{0}")]
OldLayout(String),
impl GremlinError { pub fn old_layout() -> Self; pub fn is_old_layout(&self) -> bool; }
```

Every old-layout branch (the variant, `is_old_layout`, the reader's 14-16 and shape branch, the pack reader's
sentence, LOAD's and LIBRARY's old-layout paths, History's in-memory conversion) carries a `ONE-TIME (OT-8)` comment
and is listed in the OT-8 entry (section 8).

`device_pack/xml_error.rs` (FORMAT) gives the old-layout sentence before "newer version" and the generic "can't be
read" (scout: with `READABLE_VERSIONS = [17]` a version 16 file would otherwise fall to the generic text).

### 3.3 Boxes, connections, places (FLOW, `core/flow.rs` and `core/flow/`)

```rust
pub type BoxId = String;        // a box's id, or a binding start's id
pub type ConnectionId = String;
pub const OUT: &str = "out";    // the point of a start, and of every box with one point

#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct BoxConnection { pub id: ConnectionId, pub from: BoxId, pub point: String, pub to: BoxId, pub order: u32 /* from 1, on its point */ }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Place { pub x: i32, pub y: i32 }
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Lane { pub mode: String, pub binding: Option<BoxId> }
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct StartRef { pub device: String, pub input_type: String, pub input_id: String, pub mode: String, pub start: BoxId, pub n: u32 }
```

`core/flow/xml.rs` (the one reader and writer of the three non-setting children):

```rust
pub fn connections_of(action: &Element) -> Vec<BoxConnection>;       // `from` = the action's id; order worked out
pub fn place_of(element: &Element) -> Option<Place>;
pub fn set_place(element: &mut Element, place: Option<Place>);
pub fn lane_of(action: &Element) -> Option<Lane>;
pub fn set_lane(action: &mut Element, lane: Option<Lane>);
pub fn add_connection(action: &mut Element, id: &str, point: &str, to: &str, at: Option<u32>); // at: 1-based on its point, None = last
pub fn remove_connection(action: &mut Element, id: &str) -> bool;
pub fn move_connection(action: &mut Element, id: &str, earlier: bool) -> bool; // false at the end already
pub fn settings_of(action: &Element) -> Element;   // the element without <place>, <connect>, <lane>
pub fn with_settings(action: &Element, settings: &Element) -> Element; // settings from `settings`, the rest from `action` (OK of a settings dialog writes only settings)
pub fn remap_ids(element: &mut Element, map: &HashMap<String, String>); // box ids in `to`, `binding`, and connection ids (packs, Duplicate, History restore)
```

These work on a `<binding>` element as well as on an `<action>`: on a `<binding>`, `connections_of` reads a
`<connect>` with no `point` as `OUT` and takes `from` from the start's `id`, and `add_connection` writes no `point`
attribute (3.1). FORMAT's reader and writer of `Binding.connections` call them; FLOW's tests cover both elements.

`core/flow/places.rs`: `pub fn strip_places(element: &Element) -> Element` (a deep copy with every `<place>` removed;
used by History's compare, `profile.diff`, the Library's same-configuration text and the draft fingerprint: 16 S97,
S98; 08 S141, S146, S147) and `pub fn strip_places_text(xml: &str) -> String` (RF-8: for comparing two texts that
both went through it only; it rewrites the text in a normalized form, so never compare it with a raw text or show it).

`core/flow/graph.rs` (the one walker of connections; every walk has a seen-set, 06 S200):

```rust
pub struct FlowGraph { /* boxes by id with their kind, starts, out by (box, point) in order, in by box */ }
impl FlowGraph {
    /// The graph of these starts (each with its connections, `from` = the start's id) and boxes (`<action>`
    /// elements). FLOW's own tests build graphs this way, by hand.
    pub fn from_parts(starts: Vec<(StartRef, Vec<BoxConnection>)>, boxes: &[Element]) -> Self;
    pub fn of(profile: &Profile) -> Self;                      // FORMAT, `core/flow/of_profile.rs` (3.2)
    pub fn kind(&self, id: &str) -> Option<&str>;              // None for a start
    pub fn lane(&self, id: &str) -> Option<&Lane>;            // RF-6: the box's `<lane>` as written; None for a start
                                                               // or no lane. LAYOUT uses it for `unreached()` boxes
    pub fn out(&self, from: &str, point: &str) -> &[BoxConnection];
    pub fn outs(&self, from: &str) -> Vec<&BoxConnection>;     // all points, point order then number
    pub fn ins(&self, to: &str) -> &[BoxConnection];
    pub fn starts(&self) -> &[StartRef];
    pub fn boxes(&self) -> &[BoxId];                          // every box's id, in the order the graph was given them (lists a box on a loop no start reaches)
    pub fn reach(&self, from: &[&str]) -> Vec<BoxId>;          // each box once, in first-reached order
    pub fn starts_reaching(&self, id: &str) -> Vec<StartRef>;  // users of a box (04 S71, 05 S62)
    pub fn would_loop_without_wait(&self, from: &str, to: &str) -> bool;   // 16 S24
    pub fn loops_without_wait(&self) -> Vec<Vec<BoxId>>;       // 16 S25, S26: the boxes of each such loop
    pub fn loop_returns(&self) -> HashSet<ConnectionId>;       // 16 S79 (lead, RF-3, 19:48): a connection that LEAVES a Wait box and whose target can reach that Wait box again, whatever the entry; loops without a Wait get none
    pub fn on_paths_to(&self, start: &str, target: &dyn Fn(&str) -> bool) -> HashSet<BoxId>; // 06 S36: boxes on a path from `start` to a target
    pub fn unreached(&self) -> Vec<BoxId>;                     // boxes no connection reaches
}
```

RF-5: ids are made canonical once, as they come in, by one owner: `profile_xml::canonical_ids`. The one list of ids
is `flow::xml::for_each_id` (a box's and a start's `id`, a `<connect id>` and `to`, a `<lane binding>`, anywhere under
the node); `canonical_ids` and `flow::remap_ids` both walk it, and nothing else in a box or start is an id (its kind, a
lane's mode, a point and a place are never changed). `read_input` reads each start from canonical text, so the starts
it returns are canonical (id, connection ids, `from` and `to`). Canonical is `profile_model::normalize_uuid`: lower case,
no braces, no `urn:uuid:`, hyphens in place. An id that is not a UUID stays as written. The ways in, all through that
owner: the profile file (`read_root`); a kept copy (`check_snapshot`, so every `put_input` caller, History's restore
among them); a Device Pack, Library-copy or control API import snapshot (`add_inputs`, which reads the blocks and makes
them canonical once, before anything else); and a Library file (`bound_inputs`). `add_inputs(device, inputs, actions,
shared)` gives every incoming id the profile already has (a box's, a start's or a connection's, compared without case,
whatever its form: a UUID, a word, a word with a UUID in it, one with `&`, `<` or `"`) a fresh id on the parsed blocks
through `flow::remap_ids`, so a box, start or connection already there is never replaced; one id written on a box, a
start and the connections or lanes that name it gets one fresh id. `shared` (empty for the Library copy and the control
API import) are boxes already here that the inputs link to as they are, the Device Pack's shared boxes (08 S69): their
ids stay, each must be a box in the profile, and none may come as a block. Only an `<action>` block is taken
("Incomplete library action specification" otherwise). It returns the inputs added and each id it moved (old as written,
made canonical, with its new id, in file order). The Device Pack apply has no id finder of its own: its plan's choice of
boxes, its shared boxes and its question facts follow ids through `for_each_id` on canonical blocks
(`device_pack::refs::ids_in`), the wires go in through `add_inputs` with the shared set, and the device's module file is
written after the wires so its Feedback rows follow the ids `add_inputs` moved (09 S158); when that write fails, the
wires are taken back (`take_wires_back`, the device-list entry they added included) and every file the import wrote is
put back (`undo_writes`), 08 S79. This holds on every way in, so
LOAD, ENGINE, UNDO and every other reader compare ids raw, and agree with `FlowGraph`, which also compares through
`normalize_uuid` (ids it hands back are the ones given).

RF-5 known gaps (job 61 follow-ups 4 and 5, left for the lead): (1) a `<connect>` with no `id` attribute is never visited by
`for_each_id`: it is read as id `""` and written back as `id=""`, so with a hand-written profile that already has one,
the two share `""` and `move_connection` / `take_connection` act on the first (an explicit `id=""` is remapped); the fix
belongs at the reader (refuse it or give it a fresh id), a spec question. (2) Two incoming starts or connections with the
same id that is not taken are both added (two incoming boxes with one id are refused); existing ids are not touched.
(3) `profile_diff.rs` (about line 389) keeps its own rule for which attribute is an id (`id` on `<action>` only), outside
`for_each_id`, so a remapped copy's connection ids still show as differences.
(4) A kept copy can reuse an id an import has since taken (`profile_model/snapshots.rs:113`, `put_input`): input A's box X
is freed when its binding is deleted, a pack imported onto another stick keeps X, and restoring A's old copy from History
then overwrites that box in place (04 S74), so the two inputs share one box; whether that is wanted is a spec question.
(5) The export still finds box ids by UUID text (`device_zip/wires.rs:28-70`, `uuid_matches` and its `ids_in`, in
`only_modes`): a box with an id that is not a UUID is left out of an export limited to some modes, and the import then
refuses the pack ("links to an invalid library item").
(6) `add_inputs` checks only the starts' links against the boxes (`known` in `parse_input`,
`profile_model/snapshots.rs:181-184`), not a box's own `<connect to>`: a box-to-box link to a box already here that is
not shared and not sent is moved by `remap_action_ids` (`snapshots.rs:233-241`) to a fresh id that names nothing, and
dangles until the next load drops it; only a hand-edited pack reaches this.
(7) Ids that differ only in case are handled unevenly: the duplicate-block check compares exact text
(`profile_model/snapshots.rs:167`) while the shared check uses `id_key`, so a block `FIRE` that is not shared next to a
shared `fire` is refused as "Duplicate library action entry"; two taken ids of a pack that differ only in case each get
their own fresh id (`snapshots.rs:236`, keyed by exact text), and `feedback_moved` takes the first `id_key` match
(`device_pack/apply.rs:580`), which may be the other's. Only contrived files reach this.
(8) Restore Import (`device_pack/undo.rs:128`) leaves a device-list entry the import added: `WiresUndo::remembered` is
read only when a failed import takes its wires back.

A box is a Wait box when its kind is `action_registry::WAIT`. Health's loop check and LOAD read loops through
`FlowGraph::of(profile).loops_without_wait()`; there is no separate loop report type.

### 3.4 The action registry (REG, `core/action_registry.rs`, `actions/registry.rs`)

The declaration type is in core (the actions crate depends on core, never the reverse); each declaration is in its
kind's own file.

```rust
// core/action_registry.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)] #[serde(rename_all = "snake_case")]
pub enum Heading { MapTo, AxisAndHat, LogicAndTiming, Other }
impl Heading { pub fn title(self) -> &'static str } // "Map to", "Axis and Hat", "Logic and Timing", "Other"

#[derive(Clone, Copy, Debug)] // no PartialEq: a fn pointer is not compared; tests compare `point_names`
pub enum Points {
    None,                           // nothing leaves the box
    Out,                            // one point, "out"
    Named(&'static [&'static str]), // in drawing order
    /// A number of points set by the box's own settings, declared in the kind's own file (pieces declare
    /// themselves): `set` is the name the API and QML see ("steps" for the Chain, "directions" for Hat as
    /// Buttons); `names` reads the box's settings (the Chain's `steps` gives "1".."n"; Hat as Buttons'
    /// `button-count` 4 gives North, East, South, West, Center and 8 the eight compass names and Center).
    FromSettings { set: &'static str, names: fn(&Element) -> Vec<String> },
}

pub struct ActionDeclaration {
    pub tag: &'static str,
    pub name: &'static str,             // the one shown name
    pub heading: Heading,
    pub inputs: &'static [InputType],   // accepted inputs
    pub points: Points,
    pub point_type: Option<InputType>,  // what every point passes when it is not the box's own input type
    pub changes_value: bool,            // its out point passes the changed value (16 S17)
    pub runs_while_paused: bool,        // a press runs it while the profile is paused (16 S40, S49)
    pub keeps_memory: bool,             // its run object keeps something from one event to the next that a second
                                        // control feeding it would mix: the converter's split rule (16 S307-S309)
    pub has_feedback_state: bool,       // its run object sends a state (`feedback_state`): test mode's screens and
                                        // OSC Feedback's action sources (today's `STATEFUL`: Smart Toggle, Tempo)
    pub is_timing_box: bool,
    pub what_it_does: &'static str,     // one line (16 S49; the Library's Plain actions)
    pub form: &'static str,             // its settings form, "action_plugins/<dir>/<Name>Action.qml"
    pub icon: &'static str,             // its glyph (was ui action_editor_backend::icon)
}

pub const WAIT: &str = "wait";
/// Today's `plugin_table::OFFERED_FIRST`, as tags: the Add Action Menu's default order starts with these.
pub const OFFERED_FIRST: [&str; 3] = ["map-to-vjoy", "macro", "response-curve"];
pub fn install(declarations: Vec<ActionDeclaration>);   // from actions::register_all; the first table stays, a later
                                                        // call is ignored (tests build many factories)
/// Reads, in order: the thread-local stand-in of `with_declarations`, the installed table, and in core's own unit
/// tests (`cfg(test)`) the frozen golden table `test/golden_files/action_registry.json`. An undeclared tag (the
/// test builders' `test-holder`, `test-probe`, `rec`, `vjoy`, `condition-axis`, `echo`, an unknown kind) is None.
pub fn get(tag: &str) -> Option<&'static ActionDeclaration>;
pub fn all() -> &'static [ActionDeclaration];           // sorted by tag
pub fn shown_name(tag: &str) -> String;                 // the declaration's name, else the tag itself (today's
                                                        // `health::action_name` rule)
pub fn accepts(tag: &str, input: InputType) -> bool;    // an undeclared tag accepts every input
pub fn point_names(tag: &str, settings: &Element) -> Vec<String>; // FromSettings reads the box; an undeclared tag:
                                                        // the distinct `point`s of its `<connect>`s, in file order
pub fn offered_order() -> Vec<&'static str>;            // tags: OFFERED_FIRST, then the rest by shown name (today's
                                                        // `plugin_names`: the default `action-priorities` order)
pub fn offered_for(input: InputType, vjoy_output: bool) -> Vec<&'static ActionDeclaration>; // RF-N11: today's
                                                        // `actions_for` order: the kinds that accept `input`, by
                                                        // tag (not `offered_order`; the Add Action Menu sorts it by
                                                        // the person's own order); Map to
                                                        // vJoy only when a vJoy output is set up
pub fn with_declarations<R>(declarations: Vec<ActionDeclaration>, f: impl FnOnce() -> R) -> R; // tests: a stand-in
```

`actions/registry.rs`: `pub fn declarations() -> Vec<ActionDeclaration>` (one call per kind) and `pub fn install()`;
`actions::register_all` calls `registry::install()` (a merge-only line, 3.15). Each kind file gets
`pub fn declaration() -> ActionDeclaration` beside its `register`; Chain's and Hat as Buttons' `names` functions sit
in `chain.rs` and `hat_buttons.rs`. REG writes the golden table `test/golden_files/action_registry.json` (every
field but `form`'s and `icon`'s order-free text, with `points` in its JSON form below) and its line in
`test/golden_files/README.md`; `N/actions/tests/registry.rs` checks `declarations()` against it, so core's unit tests
and the real table can't drift. No group writes its own copy of the 27 declarations.

The JSON form, the same in `actions.types`, `kinds_json` (3.10) and the golden table: `inputs` are
`InputType::name()` words (as `actions.types` gives them today, `app/shell/data_calls/bindings_read.rs:97`); `points`
is `[]` for None, `["out"]` for Out, the names for Named (`["short", "long"]`), and `{"set": "steps"}` or
`{"set": "directions"}` for FromSettings (13 S71).

A JSON table can't carry a `names` function, and the two that exist live in `actions/chain.rs` and
`actions/hat_buttons.rs`. So in core's unit tests the golden table's two FromSettings kinds get the undeclared tag's
rule as their `names`: `point_names("chain", …)` and `point_names("hat-buttons", …)` give the distinct `point`s of
the box's `<connect>`s, in file order. A core test that needs their real points (DRAFT's Chain commit test, EDIT's
`points_of` test) puts in its own declarations with `with_declarations`, with a `names` written in the test (`steps`
3 gives "1", "2", "3"). The real functions are tested in the actions crate (REG's `point_names` test).

The 27 kinds. Names, inputs and headings are today's (`health::action_name`, `plugin_table::PLUGINS`,
`qml/action_kinds.js:12-31`); inputs: A axis, B button, H hat, K key. The memory column was checked against each
kind's run object (Condition keeps the branch the last press took, `condition.rs:531`; a Cycle keeps its position,
`change_mode.rs:44`; Split Axis keeps the side, `split_axis.rs:22`); Map to vJoy and Map to Logical Device keep a
held flag and a relative loop for the one output they write, and stay "no" as 16 S309 names them (question 15 in
section 12). REG reports any other fact it finds different.

| tag | name | heading | inputs | points | point_type | value | paused | memory | feedback | timing |
|---|---|---|---|---|---|---|---|---|---|---|
| axis-delta | Axis Delta | AxisAndHat | A | Named(positive, negative) | button | | | yes | | |
| axis-sensitivity | Axis Sensitivity | AxisAndHat | A | Out | | yes | | | | |
| chain | Chain | LogicAndTiming | B K | FromSettings(steps) | | | | yes | | |
| change-mode | Change Mode | LogicAndTiming | B K | None | | | | yes | | |
| condition | Condition | LogicAndTiming | A B H K | Named(true, false) | | | | yes | | |
| description | Description | Other | A B H K | None | | | | | | |
| double-tap | Double Tap | LogicAndTiming | B K | Named(single, double) | button | | | yes | | yes |
| dual-axis-deadzone | Dual Axis Deadzone | AxisAndHat | A | Named(first, second) | | | | yes | | |
| hat-buttons | Hat as Buttons | AxisAndHat | H | FromSettings(directions) | button | | | yes | | |
| load-profile | Load Profile | Other | B K | None | | | yes | | | |
| macro | Macro | LogicAndTiming | B K | None | | | | yes | | yes |
| map-to-keyboard | Map to Keyboard | MapTo | B K | None | | | | | | |
| map-to-logical-device | Map to Logical Device | MapTo | A B H K | None | | | | | | |
| map-to-mouse | Map to Mouse | MapTo | A B H K | None | | | | yes | | |
| map-to-vjoy | Map to vJoy | MapTo | A B H K | None | | | | | | |
| map-to-xbox | Map to Xbox | MapTo | A B H K | None | | | | | | |
| merge-axis | Merge Axis | AxisAndHat | A | Out | | | | yes | | |
| pause-resume | Pause and Resume | Other | B K | None | | | yes | | | |
| play-sound | Play Sound | Other | B K | None | | | | | | |
| response-curve | Response Curve | AxisAndHat | A | Out | | yes | | | | |
| run-command | Run Command | Other | B K | None | | | | | | |
| send-osc | Send OSC | Other | A B K | None | | | | | | |
| smart-toggle | Smart Toggle | LogicAndTiming | B K | Out | button | | | yes | yes | |
| split-axis | Split Axis | AxisAndHat | A | Named(lower, upper) | | | | yes | | |
| tempo | Tempo | LogicAndTiming | B K | Named(short, long) | button | | | yes | yes | yes |
| text-to-speech | Text to Speech | Other | B K | None | | | | | | |
| wait | Wait | LogicAndTiming | B K | Out | button | | | yes | | yes |

Wait's inputs are button and key (16 S29). `root` and `reference` are not kinds any more. Double Tap's two points and
Dual Axis Deadzone's names are readings (section 12, questions 1 and 12). On screen a one-point box's point has no
label except the value changers' **out** (Response Curve, Axis Sensitivity; glossary row 278, 16 S18): Merge Axis's,
Smart Toggle's and Wait's single point is drawn unlabelled, though the file writes `point="out"`.

The lists of kinds the registry replaces (the spec names seven; the scouts and reviews found sixteen). Each owner
switches its list in its own wave; GUARDS (wave 3) makes the guard test cover every list left:

| List today | Becomes | Owner |
|---|---|---|
| `core/wiring/factory.rs` `register`/`tags` (builders) | stays the builder map; the guard compares its tags with the registry | ENGINE |
| `core/profile_model/validity.rs` names, `register_reuse_by_default` | names from the registry; reuse goes (16 S16) | LOAD |
| `actions/validity.rs:581-660` names, `reference` and `root` rules and templates | names from the registry; the reference and root rules and templates go; Wait's rule and template and the mode test's rule are registered (3.4a) | LEAVES |
| `qml/action_kinds.js:12-31` | read from the registry through `ActionKinds` (3.10) | FORMS-QML |
| `core/usages.rs` `children_of`, `leaf_actions`, `walk_actions` | deleted; `usages::reached_boxes(profile, start)` (the boxes in `FlowGraph::reach` order) replaces them, and points come from the registry | READERS |
| `core/profile_model/actions.rs:107` `child_behavior` | `point_type` | EDIT |
| `core/health.rs:484-514` `action_name` (and `binding_summary::action_name`) | `action_registry::shown_name(tag)`; readers switched by their owners: SUMMARY (`binding_summary.rs`, `binding_text.rs`), READERS (`binding_edit.rs`, `mode_notice.rs`, `usages/actions.rs`), ENGINE (`wiring/callbacks.rs`, `core/wiring/tests/monitor.rs:70`), RECORD (`core/wiring/path_record.rs:552`), HISTORY (`app/history_host.rs`), APPREAD (`app/monitor_tap.rs`, `app/test_mode/screens.rs`); HEALTH deletes `action_name` and merges after them (section 9). In the ui and app crates, which compile only at checkpoint C, these readers stay expected errors until their wave 2 owner switches them: API (`binding_summary::action_name` in `app/plugin_host/apply.rs:26, 736`, `app/shell/data_calls.rs:29`, `app/shell/data_calls/helpers.rs:282`), PAGEBACK (`ui/backends/sensitivity/read.rs:10, 105`), FORMS-A (`health::action_name` in `ui/action_editor_backend.rs:36, 337, 345`) | HEALTH, SUMMARY |
| `core/action_tree.rs` `KNOWN_TAGS` (and the whole tree editor's core half) | deleted with the file by READERS in wave 1; readers switched: `actions/action_feedback.rs` (LEAVES), `core/action_analysis.rs` (READERS); the ui readers (`ui/action_editor_backend.rs`, `base_calls.rs`, `fields.rs`, `reference.rs`) by FORMS-A in wave 2 | READERS, LEAVES, FORMS-A |
| `actions/plugin_table.rs` `PLUGINS`, `OFFERED_FIRST`, `plugin_names()`, `actions_for()` | `inputs`, `OFFERED_FIRST`, `offered_order()`, `offered_for()`; the file and its golden deleted by LEAVES; readers switched by REG (`N/actions/tests/registry.rs`), API (`app/binding_builder.rs`, `app/shell/data_calls/{bindings_read,bindings_write,tests}.rs`), FORMS-B (`app/editor_world.rs:170`), CONVWIN (`app/shell/start_steps.rs:569`, `app/shell/start_steps/tests.rs:733,763`), FORMS-A (`ui/options_window.rs:360,440`, `ui/action_editor_backend/registry.rs:81`) | LEAVES (file), the readers' owners |
| `actions/gmap_write/mod.rs` `TAGS` | from the registry | LEAVES |
| `ui/action_editor_backend.rs` `qml_file`, `icon`, `is_unknown`, `display_name`, `tag_of_name` | `form`, `icon`, `name` | FORMS-A |
| `ui/action_editor_backend/registry.rs` `TAGS` | the families stay; Reference goes | FORMS-A |
| `ui/action_editor_backend/fields.rs` `FIELDS` | stays the forms' field table (fields are the form's); Wait added, Reference out; the guard compares its tags with the registry | FORMS-A |
| `ui/action_editors/base.rs:300` `compatible_actions` (the person's order and hidden kinds) | stays the one place the `action-priorities` option is applied, over `offered_for`: `offered_kinds` (3.10) | FORMS-A |
| `app/test_mode/screens.rs:22` `STATEFUL` | `has_feedback_state` (the same two kinds; not `keeps_memory`, which would add nine) | APPREAD |
| `core/device_zip/actions.rs:17,234,253`, `core/pack_refs.rs:131`, `core/usages/actions.rs:131,563` | point names from the registry | PACK, READERS |

### 3.4a Hooks a kind's owner writes and another group registers

Every kind's "finished" rule and new-box template is registered in `actions/validity.rs` (LEAVES, wave 1), and every
gmap writer in `actions/gmap_write/mod.rs` (LEAVES). The kinds' owners write these functions, and LEAVES (merged after
COND and WAIT, section 9) adds the registration lines:

```rust
// actions/wait/rule.rs (WAIT)
pub(crate) fn finished(action: &Element) -> Vec<String>;                // wait-ms below 10, repeat-count below 1
pub(crate) fn template(ctx: &mut CreateCtx<'_>) -> Option<Element>;     // wait-ms 200, repeat-mode hold, repeat-count 2,
                                                                        // and the shared action-label, activation-mode
// actions/gmap_write/wait.rs (WAIT), the pattern of the other writers
pub(super) const DONE: bool = true;
pub(super) fn write(action: &Element, ctx: &WriteCtx<'_>) -> Option<Element>;
// actions/condition/mode_rule.rs (COND)
pub(crate) fn finished(test: &Element) -> Vec<String>;                  // one `current_mode` `<condition>`: an empty
                                                                        // mode list is unfinished (16 S44)
```

LEAVES writes `rules.register("wait", "Wait", crate::wait::rule::finished)`, the template line, `condition_rule`'s call
of `crate::condition::mode_rule::finished` for each mode test, `mod wait;` and
`if wait::DONE { rules.register_writer("wait", wait::write); }` in `gmap_write/mod.rs`.

### 3.5 Model operations, drafts and the one Undo list (EDIT, DRAFT, UNDO)

> Lead, 20:04 (UNDO-FIX after the box review part U, merged on bf/stage1): also public now: `ModelChange` (`is_empty`, `modes`, `rename_mode`), `ProfileModel::capture_change(f) -> (R, ModelChange)` and `play_change(&change, back) -> Result<(), Refusal>` (the control API journal and the plugin Applier hold a `ModelChange` and play it; API, wave 2), `forget_page_steps(place)` (PAGEBACK and ROWS-RUST call it on Discard and when a page's file is read again), `Refusal::mode_not_in_profile(mode)` ("The mode '<name>' isn't in the profile.", 04 S48), the labels `binding_undo_label_in`, `binding_redo_label_in`, `last_change_in`, and `CANT_PUT_BACK`. A step's modes include those of the starts and lane boxes that reach a changed box, before or after. A `record_step` inside another one, or inside `capture_change`, makes no step: only the window or page that owns the gesture records. A Move that changes more than places is kept as a Wiring step. A page restore only queues and takes no lock; it is registered on every `ProfileHost::bind` of a new model. Question 21 (19:53): the old-layout Python comparison tests of binding edits and History are dropped.

All in `core/profile_model/`. A refusal is one line, the same words the editor's status bar and the control API show.
UNDO creates the type in wave 0, in its own file, so the Undo list compiles at checkpoint A and EDIT imports it:

```rust
// core/profile_model/refusal.rs (UNDO; `pub mod refusal; pub use refusal::Refusal;` in mod.rs are merge-only, 3.15)
#[derive(Clone, Debug, PartialEq, Eq)] pub struct Refusal(pub String); // Display = the sentence
pub const PROFILE_RUNNING: &str = "The profile is running.";            // 04 S49
impl Refusal { pub fn running() -> Self; }                               // Refusal(PROFILE_RUNNING)
```

`InputKey` below is `profile_model::InputKey` (`core/profile_model/mod.rs:63`), not `event::InputKey`. `DraftId` is
today's `profile_model::library_ops::DraftId` (`library_ops.rs:26`), kept for the box drafts (no new `DraftKey`).

Edits (EDIT, new `flow_edit.rs`; each refuses while the profile is running with `Refusal::running()`, except
`move_boxes`):

```rust
impl ProfileModel {
    // Starts (a binding is a start, 3.1).
    pub fn add_start(&mut self, key: &InputKey, behavior: InputType) -> Result<BoxId, Refusal>; // a new binding, last among the input's starts (was add_binding)
    pub fn remove_start(&mut self, start: &str) -> Result<(), Refusal>;   // the start, its connections and the boxes only it reaches (13 S72; 05 S48, S126); the rest stay
    pub fn move_start(&mut self, start: &str, to: u32) -> Result<(), Refusal>; // its place `n` among its input's starts, from 1 (13 S72, 04 S76)
    pub fn set_virtual_button(&mut self, start: &str, virtual_button: Option<Element>) -> Result<(), Refusal>; // was keyed by (InputKey, index)
    pub fn set_behavior(&mut self, start: &str, behavior: InputType) -> Result<(), Refusal>; // removes the start's connections (04 S70; the UI asks first)
    pub fn set_note(&mut self, start: &str, note: &str) -> Result<(), Refusal>;
    pub fn starts_of(&self, key: &InputKey) -> Vec<BoxId>;                // in order: index + 1 is `n`
    // Boxes.
    pub fn add_box(&mut self, kind: &str, input: InputType, lane: Lane, place: Option<Place>, env: &CreateEnv) -> Result<BoxId, Refusal>; // settings from the kind's template for `input`
    pub fn add_box_after(&mut self, from: &str, point: &str, kind: &str, env: &CreateEnv) -> Result<(BoxId, ConnectionId), Refusal>; // Insert, a dropped Plain action: the input is what `point` passes; connected last (16 S134)
    pub fn set_box_settings(&mut self, id: &str, settings: &Element) -> Result<(), Refusal>; // through `flow::with_settings` (bindings.set, bindings.add {settings}, the Applier)
    pub fn delete_boxes(&mut self, boxes: &[&str], connections: &[&str]) -> Result<(), Refusal>; // with their connections; the boxes after stay (16 S9); a start is removed by remove_start only
    pub fn duplicate_box(&mut self, id: &str) -> Result<BoxId, Refusal>;  // settings copied, no connections (16 S15)
    pub fn move_boxes(&mut self, places: &[(&str, Place)]) -> Result<(), Refusal>; // works while the profile is running (04 S49)
    // Connections.
    pub fn connect(&mut self, from: &str, point: &str, to: &str) -> Result<ConnectionId, Refusal>; // numbered last on its point
    pub fn connect_at(&mut self, from: &str, point: &str, to: &str, order: u32) -> Result<ConnectionId, Refusal>; // bindings.connect {order}
    pub fn check_connection(&self, from: &str, point: &str, to: &str) -> Result<(), Refusal>; // the drag's red preview (16 S79)
    pub fn disconnect(&mut self, connection: &str) -> Result<(), Refusal>;
    pub fn move_connection(&mut self, connection: &str, earlier: bool) -> Result<(), Refusal>;
    // Reads.
    pub fn input_type_of(&self, id: &str) -> Option<InputType>;   // what reaches a box (16 S6, 05 S164)
    pub fn points_of(&self, id: &str) -> Vec<(String, u32)>;      // each point's name with its connection count (16 S23)
    // Modes.
    pub fn rename_mode_in_mode_tests(&mut self, old: &str, new: &str);    // and in `<lane mode>` (16 S44)
    pub fn forget_mode_in_mode_tests(&mut self, mode: &str) -> Vec<BoxId>; // returns the Conditions left with an empty test
}
```

`connect` checks in this order and refuses with: the same box, "Not connected: a box can't connect to itself."
(16 S7); a kind that doesn't take what arrives, "Not connected: <Kind> takes <a button / an axis / a hat>, and
<what arrives> is <an axis>." (16 S6, S80; for example "Not connected: Tempo takes a button, and X Axis is an axis.");
a different type from the one the box already gets, "Not connected: <Box> already gets <a button>, and <what arrives>
is <an axis>."; a loop with no Wait box, "Not connected: that would make a loop without a Wait box." (16 S24). The same
check runs for every way a connection is made (the editor, an inserted item, `bindings.connect`, the plugin Applier).
`add_box` that the kind's template can't make here refuses with today's `why_not`, "No vJoy device is set up as an
output." (`app/shell/data_calls/bindings_read.rs:99`). `create_action` loses `item` and `reuse` and becomes the
template step of `add_box`.

The one removal rule (replaces `inputs.rs:242-262`, `release` and the removal inside `drop_inputs`): a box leaves the
library only when it is deleted (`delete_boxes`), when `remove_start` removes the boxes only that start reaches, or
with its mode (04 S46). A box that loses its last connection gets its `<lane>` and stays (16 S8, S9; 04 S14, S71;
13 S188). `release` goes; `drop_inputs` removes each dropped input's starts as `remove_start` does; DRAFT's
`put_input` (`snapshots.rs:103`) puts back the snapshot's input and boxes and removes nothing.

`InputSnapshot { input, actions }` (`mod.rs:111-115`) keeps its shape: `input` is the `<input>` text with its starts,
and `actions` the text of every box its starts reach and of every box whose `<lane binding>` names one of its starts,
each once, in reach order, with its connections and place. DRAFT builds it (`snapshots.rs`); History, packs, the
Library and the API journal carry it unchanged; CONVERT reads the old content in `convert_snapshot`.

Drafts (DRAFT, `library_ops.rs` and new `box_drafts.rs` beside it): a box's settings dialog drafts one box.

```rust
impl ProfileModel {
    pub fn open_box_draft(&mut self, box_id: &str) -> Result<DraftId, Refusal>;       // copies the box's settings (05 S21, S63)
    pub fn draft_settings(&self, draft: DraftId) -> Option<&Element>;
    pub fn set_draft_settings(&mut self, draft: DraftId, settings: Element);
    pub fn commit_box_draft(&mut self, draft: DraftId) -> Result<bool, Refusal>;      // false: nothing changed, no step (05 S24)
    pub fn discard_box_draft(&mut self, draft: DraftId);
    pub fn box_drafts_have_edits(&self) -> bool; // an open box draft whose settings differ from its box (13 S68, 15 PLG-PANE-CHECK)
}
impl DraftId { pub fn number(self) -> u64; pub fn from_number(n: u64) -> Self; } // passed to QML as a number
```

`commit_box_draft` refuses with "This input was changed while its action editor was open." (`DRAFT_OUTDATED`, today's
text) when the fingerprint changed. The fingerprint is today's rule (the text of every box the box's inputs reach and
their connections) with places stripped (`flow::strip_places`), so moving boxes never makes OK fail (16 S53, S98).
OK writes only the settings (`flow::with_settings`). When the new settings have fewer points (the Chain's `steps`,
Hat as Buttons' 4-way), the commit removes the connections of the points that went, in the same step (16 S23); the
form asks first, reading `points_of(id)` through its editor record (FORMS-A). `open_box_draft`, `commit_box_draft`
and `discard_box_draft` keep `set_settings_open` true while any box draft is open; nothing else calls it.

Who drives a box draft: EDBACK's `edit_box(id)` calls `open_box_draft` and gives the `DraftId` number in its answer
(`draft`, 3.10); FORMS-A's per-box editor record (`ActionEditorBackend`) is keyed by that number and reads and writes
the draft with `draft_settings` and `set_draft_settings`; EDBACK's `box_ok(draft)` runs
`record_step(FlowEditor, Settings, "Edit <name>", |m| m.commit_box_draft(draft))` and `box_cancel(draft)` runs
`discard_box_draft`. The pages open no box drafts in stage 1 (their Edit in Flow Editor opens the editor).

What an editor works for: `ItemRef` (`library_ops.rs:30-33`) keeps its name and its two variants, so the callers that
build `ItemRef::Input(key)` don't change. `Input(InputKey)` is an input itself (CONTROLBOX's `BindingAt`, below);
`Draft(DraftId)` is now a box draft, no longer a pane's copy of an input. Every reader that today takes the input out
of a pane draft (`ItemRef::Draft(d) => model.draft(*d).map(|d| d.item()…)`: `app/editor_world.rs:277, 339`,
`app/editor_worlds/curve_world.rs:67-68`, `app/editor_worlds/picker.rs:38-39`,
`ui/action_editor_backend/response_curve.rs:582-583`, `ui/action_editor_backend/play_sound.rs:24`) calls DRAFT's one
reader instead:

```rust
// core/profile_model/box_drafts.rs (DRAFT)
impl ProfileModel {
    /// The input an editor works for: `Input(key)` that input; `Draft(d)` the input of the first start that reaches
    /// the draft's box (`FlowGraph::starts_reaching`, first in its order, 16 S6: its input type is what reaches the
    /// box). None when no start reaches the box (it has only its `<lane>`), or the draft or the input is gone.
    pub fn item_input(&self, item: &ItemRef) -> Option<&Input>;
    pub fn draft_box(&self, draft: DraftId) -> Option<&str>;   // the box a draft edits
}
```

The editor record follows the box (FORMS-A, `ui/action_editor_backend.rs:172-180`): `Record.at: BindingAt` becomes
`Record.item: ItemRef` (always `ItemRef::Draft` of the box draft the form was opened with), and `Record.action` is
the box's id. `node` and `parent` go with the tree, `pending` with `insert_action`, `released` with `release`;
`enumeration_index` stays (`map_to_xbox.rs:183`). `EditorWorld::binding_redrawn` and `editor_objects` (the tree's
redraw and `getActions`' objects, `action_editor_backend.rs:113-116`) lose their callers and go; each implementor's
owner deletes its two methods in wave 2: `app/editor_world.rs` with its `EditorUi` trait and `QtEditorUi`,
`app/editor_worlds/tests.rs` and `app/editor_install/tests.rs` (FORMS-B), `ui/sensitivity_world/qt.rs` (PAGEBACK),
`ui/action_editor_backend/tests.rs` (FORMS-A); `ui/action_tree_editors/tests.rs` goes with CONTROLBOX's deletion.
The trait's other methods (`start_new`, `actions_for`, `create_env`, …) keep their signatures. CONTROLBOX's
`BindingAt { item, root }` (`ui/profile_qml/bindings.rs:47`) keeps its fields and methods: `item` is
`ItemRef::Input` of the start's input and `root` is the start's id (a converted file keeps the old Root's id as the
start's id, 3.1), so its holders (`ui/profile_qml/buttons.rs`, the app's test worlds, `app/test_mode/main_run/tests/e2e.rs`)
build it as today.

What goes with the pane (DRAFT): the whole-binding pane drafts `open_draft`, `copy_binding`, `draft_fingerprint`,
`draft_set_mode`, `draft_set_behavior` and every other `draft_*` of the pane (`library_ops.rs:240-246`, `:931`),
`commit`, `discard`; and `reference_copy`, `adopt`, `pick_list`, `create_action`'s reuse and
`register_reuse_by_default` (16 S15, S16).

The one Undo list (UNDO, new `undo_list.rs`, `undo_record.rs`):

```rust
pub const BINDING_UNDO_STEPS: usize = 50;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum StepPlace { FlowEditor, DeviceBindings, Keyboard, LogicalDevice, Osc }
impl StepPlace { pub fn words(self) -> &'static str } // "Binding Flow Editor", "Device Bindings", "Keyboard", "Logical Device", "OSC"
/// Wiring: boxes, connections and starts added, removed or reordered. Settings: a box's settings (a dialog's OK),
/// a Note, Treat as. Move: places only (a drag, Tidy, Align, Distribute: 16 S93, S100; 04 S49), the one kind that
/// runs while the profile is running. A page's own layout step is not a StepKind: it comes through `push_page_step`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind { Wiring, Settings, Move }
pub enum UndoOutcome { Model, Page { place: StepPlace } }
pub type PageRestore = Box<dyn FnMut(&serde_json::Value) + Send>;

impl ProfileModel {
    /// One named step for the person's own edit: the boxes and inputs `f` changed, before and after. No change, no
    /// step; a Refusal, no step. While the profile is running only `StepKind::Move` runs. Clears Redo (16 S91).
    pub fn record_step<R>(&mut self, place: StepPlace, kind: StepKind, label: &str,
        f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>) -> Result<R, Refusal>;
    /// A page's own layout step (groups, order, names; the OSC page's address and settings): its before and after.
    /// `passes_lock`: the OSC page's feedback steps, the one page step the edit lock lets through (04 S49; today
    /// `control_layout/events.rs:46` `feedback_only`).
    /// `device`: the device the step's layout belongs to (`PagePart.device`; None for a page with no device); a Discard of
    /// one device's held layout drops only the page steps with that device (05 S122a, 06 S83).
    /// [changed 2026-12-23, taken as recommended overnight under the user's answer 9, 21:15; to be confirmed,
    /// D-BINDING-FLOW-STAGE1-OVERNIGHT]
    pub fn push_page_step(&mut self, place: StepPlace, device: Option<&str>, label: &str, modes: Vec<String>,
        before: serde_json::Value, after: serde_json::Value, passes_lock: bool);
    /// Who puts a page's state back: each binding page registers its restore when it binds to the model (ROWS-RUST).
    /// `binding_undo` and `binding_redo` call it with the step's `before` (Undo) or `after` (Redo), whichever window
    /// pressed Ctrl+Z (16 S88), and answer `UndoOutcome::Page { place }`. A page step whose place has no restore is
    /// dropped and logged. The restore must not call back into the model: it updates the page and queues a redraw.
    pub fn set_page_restore(&mut self, place: StepPlace, restore: Option<PageRestore>);
    pub fn binding_undo(&mut self) -> Result<Option<UndoOutcome>, Refusal>;
    pub fn binding_redo(&mut self) -> Result<Option<UndoOutcome>, Refusal>;
    pub fn can_binding_undo(&self) -> bool;   // false while a settings dialog is open (16 S84); while the profile is
                                              // running, only when the newest step is a Move or passes the lock
    pub fn can_binding_redo(&self) -> bool;   // the same rule on the newest Redo step (04 S49: "Redo then works for
                                              // the move it took back")
    pub fn binding_undo_label(&self) -> Option<String>;  // the bare label; the UI writes "Undo <label>"
    pub fn binding_redo_label(&self) -> Option<String>;
    pub fn last_change(&self) -> Option<String>;
    pub fn set_settings_open(&mut self, open: bool);     // 16 S84 only: greys Undo and Redo while a dialog is open
}
```

Two facts, two owners: "a settings dialog is open" (`set_settings_open`, UNDO; Undo greyed, 16 S84) and "a settings
dialog has edits not applied" (`box_drafts_have_edits`, DRAFT; `profile.state.settings_open`, 13 S68; the plugin
Applier's and the control API's refusal, 13 S58 (4), 15 PLG-PANE-CHECK).

A label says where it was made when it is not the window that shows it: the editor shows "Undo Add connection Tempo
(short) → Smart Toggle" for its own step and "Undo Rename Button 3 (Device Bindings)" for a page's. The list empties
when another profile opens and drops steps whose `modes` name a deleted mode (16 S91); `record_step` takes a step's
modes from the inputs it changed and the `<lane mode>` of the boxes it changed. The program-driven lists stay apart
(16 S90): `app/api_journal.rs` (`undo {scope: api}`), the plugin Applier, Search's fix and Manage Modes' `ModeSteps`;
their edits never call `record_step`. A journal step keeps, before and after, the inputs and the boxes it touched
(each box's element, or none when it didn't exist) and puts back exactly those; it never removes a box by a rule
(13 S188: the box `bindings.disconnect` leaves unreached stays through Undo and Redo).

Side tables of a step (U-12, `undo_record.rs`). Beside the library the model keeps three tables per box id:
`obj_gen` (the box's object generation: a new object is a new generation, 05 S41), `made_types` (the input type the box
was made with, set by `create_action` (every box made from a template: `add_box` and `add_box_after` through `make_box`, and the app and UI callers) and by `duplicate_box`; a refused `add_box_after` removes it) and `bound_types` (the type a binding read from the file
gave it; it wins over `made_types`). A step's change carries, for each box it changed, those three entries before and
after (`BoxTables { generation, made, bound }`, None meaning no entry), and every play of a side writes that side's
`made_types` and `bound_types` entries back. The split rule, by how a side is played (`Play`):

| Play | `made_types` and `bound_types` | `obj_gen` (the object) |
|---|---|---|
| Rollback: a refused edit, or a locked Move that changed more than places (`record_step`'s Err arm) | restored to the entry the box had before the edit | restored too: a rolled-back edit never happened, so the box keeps its old object (U2-1) |
| Undo, Redo: carried per side | the step's own side, so Undo gives back the type the box had before the step and Redo the type after it | U-12's rule: a new object when the box is put back where none is, or over a box of another type; the same object when it is put back over one of its own type (an Undo or Redo is a change) |

A mode delete drops only the parts of a step that name the mode (16 S91): the mode's inputs, the boxes put into or taken
from its lane, the mode among those the step names, and a page part that names it. A step whose boxes all still exist
keeps its other parts and stays playable; it goes only when the delete took a box the step changes or nothing is left
of it (`forget_mode_in_binding_steps`, the same split `forget_page_steps` makes for a combined step's page part).

The edit lock (UNDO, `load.rs` 184-200): `refuse_edit` stays for every edit; `move_boxes`, `record_step` with
`StepKind::Move` and a page step with `passes_lock` pass it; Undo and Redo while the profile is running run only for
those steps (04 S49). UNDO adds two `ProfileModel` fields, `binding_undo: undo_list::BindingUndo` and
`settings_open: bool`, and DRAFT one, `box_drafts: box_drafts::BoxDrafts`; each type implements `Default`, and the
lead adds the fields and their `Default::default()` where `mod.rs` builds the model (3.15).

### 3.6 The engine (ENGINE, `core/wiring/`)

One run object per box, built from its element by today's `ActionBuilder` (`fn(&Element, &BuildContext) ->
Result<Option<Box<dyn Action>>>`); builders no longer build children (`build_ids`, `build_ids_as`, `build_id`,
`build_root`, the `bound` map and the depth limit go). `BuildContext::behavior()` is the input type the box works as,
from what reaches it.

```rust
// core/wiring/context.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct BoxIndex(pub u32);
#[derive(Clone, Debug)] pub struct Arrival { pub connection: Option<ConnectionId> /* None from a start */, pub around_loop: bool, pub round: u32 }
impl ActionContext<'_> {
    /// Runs the connections leaving `point` of the box running now, lowest number first, each to its end before the
    /// next (16 S19); each gets its own copy of `value` (16 S17); a box that fails stops only its own connection
    /// (16 S22). True when any box acted.
    pub fn emit(&mut self, point: &str, event: &Event, value: &Value) -> bool;
    /// The same from a Run timer the box set: `from` is `current_box()` read when the timer was set.
    pub fn emit_from(&mut self, from: BoxIndex, point: &str, event: &Event, value: &Value) -> bool;
    pub fn current_box(&self) -> BoxIndex;
    pub fn arrival(&self) -> &Arrival;
    pub fn current_mode(&self) -> &str;        // the mode the program is in now (16 S42)
    pub fn keep_release_while_paused(&mut self); // a Hold loop: its starting control's release still arrives while paused (16 S39)
}
```

The properties set around an emit travel with it: what a box sets with `ActionContext::with_property`
(`context.rs:65`; today's `OneEnd` and `DisableAutoRelease`, set by Condition, Double Tap, Smart Toggle and Tempo around
their children) is seen by every box that emit reaches, downstream through further emits, and `emit_from` restores the
properties saved when the timer was set (today's `timer_keeping_properties`, `context.rs:122`). Map to vJoy and Map to
Logical Device read them as today.

Wait rounds (ENGINE): when a Wait box's timer calls `emit_from`, the engine numbers the round in `Arrival.round`
(the first run is round 1) and, when a path record is wanted, starts a new `PathRecord` marked `round: Some(n)`
(16 S108, 06 S196). An unknown kind's box (`UnknownAction`, 16 S5) runs nothing and emits nothing: a connection into it
brings it nothing and nothing leaves it.

The `Action` trait (`core/wiring/actions.rs`): `process` keeps its signature and is called once per arrival (16 S10,
S12). `always_execute` goes (the registry's `runs_while_paused`). `waits_for_end`, `reset` and `work_out_centred` act
on the box alone; the engine walks the boxes. `explain` becomes:

```rust
fn explain(&self, value: &Value, inputs: &dyn InputState, mode: &str) -> Explain { Explain::Pass }
pub enum Explain { Pass, Points(Vec<String>), Stop(Reason) } // Points: the points a press would take (a Chain step is "2")
```

Today `explain(&self, value, inputs) -> Option<Reason>` (`wiring/actions.rs:65`); its implementors change in wave 1 by
their owners: the default and the sequence's in `core/wiring/actions.rs` (ENGINE), `actions/condition.rs:779` (COND),
`actions/tempo.rs:387` (TIMED), `actions/hat_buttons.rs:114` (SHAPES). `ActionSequence`, `action_ids`, `collect_ids`
and `work_out_readers` go.

```rust
/// Whose observers a wiring reports to: the Run's program-wide registry (a `static`, `observe.rs:53-56`, which can't
/// become an `Arc`), or one of its own (a test; Preview in stage 3).
pub enum ObserverSet { Run, Own(Arc<Observers>) }
impl ObserverSet { pub fn get(&self) -> &Observers } // Run: `observe::observers()`
impl Wiring {
    pub fn build(profile: &Profile, factory: &ActionFactory) -> Result<Wiring>;   // ObserverSet::Run
    pub fn build_with_logical_device(profile: &Profile, factory: &ActionFactory, logical: LogicalDevice) -> Result<Wiring>; // as today, ObserverSet::Run
    pub fn build_with_observers(profile: &Profile, factory: &ActionFactory, logical: LogicalDevice, observers: ObserverSet) -> Result<Wiring>;
    pub fn observers(&self) -> &Observers;
    pub fn left_out(&self) -> &[LeftOut];
}
pub struct LeftOut { pub boxes: Vec<BoxId>, pub why: LeftOutWhy }
pub enum LeftOutWhy { LoopWithoutWait, Unfinished }
```

A loop with no Wait box no longer fails the build: its boxes are left out and the user log gets one line, "These boxes
loop without a Wait box, so the profile leaves them out: <names> (<control>, Mode <mode>)." (16 S26, 06 S199). While
paused, a start runs only the boxes `FlowGraph::on_paths_to` finds for `runs_while_paused` boxes (06 S36, 16 S40). A
release after a mode change reaches the boxes the press went through, each once per connection that brings it
(06 S38). Wait rounds continue the starting event's Logical Device chain (06 S94a), with `MAX_HOPS` 8 unchanged.

ENGINE owns every call site in its files that reports to observers: the seven calls of the static registry today
(`runtime.rs:371`, `:557`, `:559`; `dispatch.rs:80`, `:354`, `:388`, `:582`) switch to the wiring's own
`observers()`, and the engine calls RECORD's `note_step_begin`, `note_taken` and `note_step_end` (3.7) around each box.
ENGINE also owns the per-observer axis rate window (3.7) in `dispatch.rs` (today's `path_row_due`, `:362`) and its
window-end record, sent from the run timers (`run_due_timers`) when no newer axis event came. RECORD owns the types
and functions of 3.7 that these calls name. ENGINE and RECORD are merged in the same batch (section 9).

### 3.7 The reason record and observers (RECORD, `core/wiring/path_record.rs`, `observe.rs`, `binding_stats.rs`)

```rust
pub struct PathRecord {
    pub device: String, pub device_name: String, pub control: String, pub raw: f64,
    pub claim: ClaimStep, pub mode: String,
    pub bindings: Vec<BindingReason>,
    pub steps: Vec<PathStep>,          // every box that ran, in run order (06 S196)
    pub round: Option<u32>,            // Some(n): this record is round n of a Wait loop
    pub actions: Vec<String>,          // kept for the PATH line: the shown names of `steps`
    pub outputs: Vec<String>,
    pub steps_us: Vec<(String, u64)>,
}
pub struct PathStep {
    pub binding: u32,                  // the BindingId.n it belongs to
    pub box_id: String, pub kind: String, pub name: String,
    pub came_in_on: Option<String>,    // connection id; None from the start
    pub took: Vec<TakenConnection>,
    pub stop: Option<Reason>,          // where the press stopped
    pub value_in: Option<f64>, pub value_out: Option<f64>, // axes
    pub runs: u32,                     // 1, 2, 3… for a box reached again by this event (16 S108)
    pub us: u64,
}
pub struct TakenConnection { pub connection: String, pub point: String }
pub enum Reason { Ran, AnotherMode { mode: String }, ConditionFalse { condition: String }, Paused, OutOfRange,
    LeftOut { boxes: Vec<String> }, Failed { text: String }, Other { text: String } }
impl Reason { pub fn words(&self) -> String } // the Path row writes "not run: <words>", the chart "stopped here: <words>" (16 S109)
pub fn note_reason(reason: impl FnOnce() -> Reason);                  // as today (Condition)
pub fn note_step_begin(box_id: &str, came_in_on: Option<&str>, value_in: Option<f64>); // the engine calls these, never an action
pub fn note_taken(point: &str, connection: &str);
pub fn note_step_end(value_out: Option<f64>, us: u64);
```

`note_list` goes. With no record wanted, each `note_*` is one check (06 S196; the allocation test
`unticked_the_path_row_builds_nothing_and_allocates_nothing` keeps passing).

`Reason` exists today (`path_record.rs:80`, with a private `text()`): RECORD changes it to the variants above and a
public `words()`.

`observe.rs`: `Observers::new()` becomes `pub const fn new()` (today `pub(super)`, `observe.rs:61`); `observers()`
stays the Run's registry (`&'static Observers`); `RunObserver` gains `fn axis_rate(&self) -> Option<f64> { None }`:
records per second, read for every axis event by an observer that wants paths; the wiring builds that observer no
record inside the rate window and builds one for the last value when the window ends (06 S203; ENGINE's code, 3.6).
`BindingId { device, control, mode, n }` is unchanged; `n` is the start's place.

### 3.8 Layout (LAYOUT, `core/flow_layout.rs` and `core/flow_layout/`)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Size { pub w: i32, pub h: i32 }   // chart units
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Align { Left, Right, Top, Bottom, Center, Middle }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Distribute { Horizontal, Vertical }
pub struct LayoutInput<'a> { pub graph: &'a FlowGraph, pub modes: &'a [Mode], pub shown: Shown, pub placed: &'a HashMap<BoxId, Place> }
pub enum Shown { Everything, Control { device: String, control: String }, Binding { start: BoxId } } // Binding: a row's hover picture (16 S121)
pub struct Laid { pub lanes: Vec<LaneBox>, pub places: HashMap<BoxId, Place>, pub gates: HashMap<BoxId /*start*/, (Place, Place)> }
pub struct LaneBox { pub mode: String, pub top: i32, pub height: i32, pub bindings_total: u32 }
pub fn lay_out(input: &LayoutInput) -> Laid;                        // boxes with a place keep it (16 S99)
pub fn tidy(input: &LayoutInput, which: Option<&[&str]>) -> Vec<(BoxId, Place)>; // Tidy Everything / Selection (16 S100)
pub fn align(places: &[(BoxId, Place, Size)], how: Align) -> Vec<(BoxId, Place)>;
pub fn distribute(places: &[(BoxId, Place, Size)], how: Distribute) -> Vec<(BoxId, Place)>;
pub const BOX: Size; pub const CHIP_BELOW_ZOOM: f64 = 0.6; pub const ZOOM_MIN: f64 = 0.1; pub const ZOOM_MAX: f64 = 4.0;
```

`Align` and `Distribute` take the Device Mapping Editor's choices (`deviceMap.align.*`: left, right, top, bottom,
center, middle; `distribute.h`, `.v`). Same input, same output, always (16 S99). Every box has the one size `BOX`
(`Size { w: 160, h: 56 }`, a detail decided here): a long name is elided in QML, and a chip drawn below 60% zoom sits
inside the same footprint, so the layout never needs QML's text sizes; `align` and `distribute` take each box's size
so a later size per kind needs no new call.

### 3.9 Small paths on the rows (SUMMARY, `core/binding_summary.rs`, new `core/binding_summary/path.rs`)

```rust
#[derive(serde::Serialize)] pub struct RowPaths { pub paths: Vec<SmallPath> /* the first three */, pub more: u32 /* "+N more bindings" */, pub all: Vec<SmallPath> /* the hover */ }
#[derive(serde::Serialize)] pub struct SmallPath { pub start: BoxId, pub plain: Option<String> /* one plain output: its chip */, pub tags: Vec<PathTag>, pub folded: u32 /* "… +N" after the sixth */ }
#[derive(serde::Serialize)] pub struct PathTag { pub box_id: BoxId, pub kind: String, pub text: String, pub cant_send: Option<String>, pub warning: Option<String>,
    pub fork: Vec<PathBranch>, pub joins: bool, pub repeats: bool }
#[derive(serde::Serialize)] pub struct PathBranch { pub point: String, pub tags: Vec<PathTag> }
pub fn row_paths(profile: &Profile, device: &str, input_type: &str, input_id: &str, mode: &str) -> RowPaths;

// core/binding_summary/gates.rs: the gate texts, one owner for the editor's chart and the rows' hover (16 S70-S75)
#[derive(serde::Serialize)] pub struct GateText { pub text: String, pub state: String /* "active", "not active", "inherited" */ }
#[derive(serde::Serialize)] pub struct Gates { pub mode: GateText,
    #[serde(skip_serializing_if = "Option::is_none")] pub claim: Option<GateText>, // None: every output on the path is an Xbox output (question 14 a)
    pub pause: bool }
pub fn gates(profile: &Profile, start: &StartRef, facts: &dyn crate::health::Facts, active_mode: &str, paused: bool) -> Gates;
```

`claim` is None, and no Claim gate is drawn, on a path whose outputs are all Xbox outputs (the record's
`ClaimStep::NoClaimStep`, `core/wiring/path_record.rs:65-66`); a path with a vJoy output too has the vJoy claim
(question 14 a). EDBACK's `chart_json`, ROWS-RUST's `hover` role and EDCANVAS's gate read the same `Option`.

`cant_send` is today's chip tooltip text (16 S122). `action_name` goes (the registry's `shown_name`). The rows' hover
picture (16 S121) is drawn from the row's `hover` role: `{start, gates (Gates), boxes: [{id, kind, name, place}],
connections: [{id, from, point, to, order}]}`, which ROWS-RUST builds from `flow_layout::lay_out` with
`Shown::Binding { start }` and `binding_summary::gates`; EDBACK's `chart_json` uses the same `gates`.

### 3.10 The Binding Flow Editor's backend (EDBACK) and its QML

The window is `qml/WindowBindingFlowEditor.qml`, memory name `binding-flow-editor` (`ToolWindowMemory`), window key
`flowEditor` (13 S161), title "Gremlin-Platforms R2 1.1.0 - Binding Flow Editor - <profile file>" (01 S57). It owns one
`FlowEditor {}` (`import Gremlin.Backend`, `ui/flow_editor_model.rs`; rules in `ui/flow_editor_window.rs`; the program
side `app/flow_editor_host.rs`, installed as `trait FlowEditorEnv`). All texts are made in Rust; QML lays them out.

Properties (each `QString` JSON unless named; NOTIFY `changed` unless named):

| Property | What |
|---|---|
| `title` | the window title |
| `chart_json` | `{lanes: [{mode, title, active, total, shown, bindings: [{start, control: {device, device_name, control, label, treat_as?}, gates: {mode: {text, state}, claim?: {text} (left out when no Claim gate is drawn, 3.9), pause: bool}, boxes, connections}], inherited: {text, sub}}]}`; a box `{id, kind, name, line, place: {x, y}, placed: bool, points: [{name, label, number_shown}], mark?: {kind: warning or error, text}, shared?: text, treat_as?: text, keeps_running_while_paused: bool}`; a connection `{id, from, point, to, order, number?, loop_back: bool}` |
| `visible_json` | the same shape, only what is in the viewport (16 S103) |
| `setup_json` | the Setup tree: devices with controls (each `{id, device, control, label, bound}`), the Logical Device, modes, outputs; every row has an `id` (`"<device>/<control>"`, `"mode/<name>"`, `"output/<name>"`) that `setup_select(row)` takes |
| `library_json` | the docked panel: `{fits: {text, on}, groups: [{title: "Plain actions (n)", open, rows: [{name, tag, heading, what_it_does, enabled}]}]}`; the rows in `offered_kinds` order (16 S135) |
| `status_json` | `{view, shown, mode, last, editing?, running_note?}` (16 S66) |
| `lights_json` (NOTIFY `lightsChanged`) | `{event: press, release or move, at_ms, boxes: [{id, runs?, round?, value_in?, value_out?, stop?}], connections: [{id, value?, us}], gates: [{start, text}], status}` |
| `found_json` (NOTIFY `found`) | `{device, control, text: "found: you pressed it"}` (16 S105) |
| `refusal` | the last refusal sentence, for the status bar (16 S80) |
| `running`, `paused`, `settings_open`, `can_undo`, `can_redo`, `follow_presses` (bool) | state |
| `undo_text`, `redo_text` | "Undo <name>", "Redo <name>" |
| `zoom_percent` (int) | 10-400 |

Invokables (each returns `QString`: "" when done, else the refusal sentence): `show_control(device, control, mode)`,
`show_everything()`, `setup_filter(filter, find)`, `setup_select(row)`, `select_box(id, add)`,
`select_connection(id)`, `select_area(x, y, width, height)`, `select_all()`, `select_none()`,
`connect(from, point, to)`, `check_connection(from, point, to)`, `delete_selection()`, `delete_box(id)`,
`delete_connection(id)`, `move_earlier(connection)`, `move_later(connection)`, `add_box(kind, x, y, after)` (`after`
is "" or `{"box": id, "point": name}` as JSON), `duplicate_box(id)`, `move_boxes(json)` (`[{"id", "x", "y"}]`),
`tidy_everything()`, `tidy_selection()`, `align(how)`, `distribute(how)` (`how` the `Align` / `Distribute` names in
lower case: `left` … `middle`, `horizontal`, `vertical`), `undo()`, `redo()`, `edit_box(id)` (returns
`{form, title, box, mode, in_loop, draft}` JSON and emits `openSettings`; for a box it opens the box draft (3.5) and
`draft` is the `DraftId` number; for a start (the control's box, 16 S85) `form` is `qml/FlowControlSettings.qml`,
`draft` is 0 and the dialog edits through CONTROLBOX's binding model at once), `box_ok(draft)`, `box_cancel(draft)`,
`select_box_by_label(label)` (13 S170: "No box is named <label>." or "<n> boxes are named <label>." when not exactly
one), `insert_menu(box, point)` (JSON `OfferedKinds` of 3.10a for what that point passes; the canvas menu with no box
uses the shown control's type), `library_filter(find)`, `fits_toggle()`, `insert_item(name, x, y, onto)`,
`press_found(device, control)` (from `qml/flow_find.js`, 16 S105), `set_viewport(x, y, width, height, zoom)`,
`set_zoom(percent)`, `set_follow_presses(on)`, `panel_state(panel)` / `set_panel_state(panel, json)` (panels `setup`,
`library`: pinned, open, width, kept in the program settings through `ui/device_map/options.rs`
`side_panel_state(cfg, "flow-setup")` and `"flow-library"`, the dict the Device Mapping Editor's panels use, 16 S55,
S65, 01 S261; EDBACK adds the two ids' defaults beside `register_panels` if `clean_side` needs them), `reset_panels()`.
Questions 9 and 10 are answered a) (the user): `add_binding(device,
control, mode)` (a start on a control with none in that mode, through `add_start`, as one Undo step; the id
`flowEditor.binding.add`) and `move_binding(start, earlier)` (through `move_start`, among that control's starts in the
mode; the ids `flowEditor.binding.moveEarlier` and `flowEditor.binding.moveLater`).
The last filter and Follow Presses are kept in the window memory (`ToolWindowMemory` `binding-flow-editor`, EDFRAME).
Signals: `changed`, `lightsChanged`, `found`, `openSettings(json)`, `closeSettings`. The canvas menu's rows run the
declared ids of 3.11 (`flowEditor.box.add` with its `kind`, and the others), so they need no ids of their own.

Press to find (16 S105, whether the profile is running or not): `qml/flow_find.js` (EDCANVAS) copies the Device Mapping
Editor's algorithm (`qml/rig_find.js` `findTick` and `_findPressed` over the hardware reads `hwButton`, `hwAxis`,
`hwHat`; never imported) on a 50 ms timer while the window is open, over the same live hardware state, and calls
`press_found`; EDBACK sets `found_json`. It reads the hardware, not the Run, so it works while the profile is stopped.

Opening: `Main.openBindingFlowEditor(device, control, mode)` (SHELL, `qml/MainWindows.qml` beside
`openBlankDeviceMappingEditor`; empty arguments open it as it was left). The arguments are strings: `device` the device's guid text, `control` `"<input_type> <input_id>"` (for example `"button 3"`), `mode` the mode's name; they are also the `args` of `window.open {id: tools.bindingFlowEditor, args}`. A Setup tree row id is `"<device>/<control>"`, with the same device and control texts. One window (`Helpers.createHere` already
returns the open one). The live observer is added when the window opens and removed when it closes (06 S202); it hands
records to the Qt thread through a channel (precedent `app/test_mode/main_run.rs` `RunEvents`), sets `axis_rate` to
Trace's axis rate, and the lights fade in QML 2 s after the event (16 S107).

`qml/action_kinds.js` keeps lines 33-255; `attach(item, type, specs, key)` takes the key from the item's own window
(`Window.window`) when none is given, so a form opened in the editor declares its actions under `flowEditor` (16 S52,
13 S167). Its cache `_types` is keyed today by the kind alone (`action_kinds.js:162-188`), so the first window to open
a kind's form would own every later copy (the Response Curve form also opens in the Sensitivity window,
`qml/SensitivityCurveEditor.qml:13`): FORMS-QML keys it by kind and window (`type + "@" + key`) in `attach`, `detach`
and `run`. The registry reaches QML through `ActionKinds {}` (`ui/action_kinds_model.rs`, FORMS-A): `kinds_json` =
`[{tag, name, heading, heading_title, inputs, points, changes_value, what_it_does, form, icon}]` in the JSON form of 3.4.

### 3.10a The offered kinds (FORMS-A, `ui/action_editors/offered.rs`)

One list for every place that offers kinds (05 S4, S6, S8; 16 S51, S135, S156; 01 S53): the editor's Insert menu and
canvas menu and the docked Plain actions (EDBACK), the row menu's Insert (ROWS-RUST `insert_kinds`), the Add Action
Menu option (FORMS-A). It applies the person's `action-priorities` order and hidden kinds over the registry, with
today's `compatible_actions` (`ui/action_editors/base.rs:300`) as its one rule:

```rust
#[derive(serde::Serialize)] pub struct OfferedKinds { pub quick: Vec<OfferedKind> /* the first three */, pub groups: Vec<OfferedGroup> }
#[derive(serde::Serialize)] pub struct OfferedGroup { pub title: String /* Heading::title */, pub kinds: Vec<OfferedKind> }
#[derive(serde::Serialize)] pub struct OfferedKind { pub tag: String, pub name: String }
pub fn offered_kinds(input: InputType, vjoy_output: bool, priority: &serde_json::Value) -> OfferedKinds; // over action_registry::offered_for
```

`EditorWorld::actions_for(&self, behavior)` (`ui/action_editor_backend.rs:84`) keeps its signature; the app's
implementation (`app/editor_world.rs`, FORMS-B) answers it from `offered_for`, so the other implementations
(`ui/sensitivity_world/qt.rs:43`, the test worlds) need no change for it.

### 3.11 Declared action ids

New ids (13 S120 scheme; every one gets its line in `N/app/tests/data/action_ids.txt`, written by the lead at the merge
with `write_action_ids`):

| Where | Ids |
|---|---|
| Main window (13 S162) | `tools.bindingFlowEditor` (toolbar Flow Editor, Tools › Mapping › Binding Flow Editor, the Command Palette; open id for `window.open {id, args: {device, control, mode?}}`) |
| Rows (13 S163, S164) | `bindings.row.editInFlow`, `keyboard.row.editInFlow`, `logical.row.editInFlow`, `osc.row.editInFlow` (menu item, hover button, double-click, Enter, Ctrl+E; enabled while the profile is running); `bindings.row.insertItem`, `keyboard.row.insertItem`, `logical.row.insertItem`, `osc.row.insertItem` (`{row, item}`, `item` a tag; disabled while the profile is running with "The profile is running.") |
| Editor, Undo (13 S168) | `flowEditor.undo`, `flowEditor.redo` |
| Editor, looking (13 S169) | `flowEditor.show.control`, `flowEditor.show.everything`, `flowEditor.setup.select`, `flowEditor.setup.filter`, `flowEditor.followPresses`, `flowEditor.zoom`, `flowEditor.zoomToSelection`, `flowEditor.zoomFit`, `flowEditor.panel.fold`, `flowEditor.panel.pin`, `flowEditor.panel.reset`, `flowEditor.help` |
| Editor, selecting (13 S170) | `flowEditor.select.box`, `flowEditor.select.connection`, `flowEditor.select.area`, `flowEditor.select.all`, `flowEditor.select.none` |
| Editor, moving (13 S171) | `flowEditor.box.move`, `flowEditor.align`, `flowEditor.distribute`, `flowEditor.tidy.everything`, `flowEditor.tidy.selection` |
| Editor, connections (13 S172, S173) | `flowEditor.connection.add`, `flowEditor.connection.delete`, `flowEditor.connection.moveEarlier`, `flowEditor.connection.moveLater` (`flowEditor.connection.fromSetup` comes with stage 2: question 8) |
| Editor, boxes (13 S174) | `flowEditor.box.add`, `flowEditor.box.delete`, `flowEditor.box.duplicate`, `flowEditor.delete`, `flowEditor.box.edit` |
| Editor, docked panel (13 S176, S177, stage 1 part: question 18) | `flowEditor.library.select`, `flowEditor.library.filter` (`find`, `fits` only), `flowEditor.flow.insert` (`item` a Plain action's shown name, `x`, `y`, `onto`); `flowEditor.library.open` and the `show` and `level` arguments come with stage 2 |
| Update window (13 S184) | `convert.chooseZip`, `convert.saveZipAndConvert`, `convert.notNow`, `convert.showZipFile`, `convert.deleteOldFiles`, `convert.keepThem` |
| Wait's form | its own `editor.wait.*` ids, as the other forms declare theirs (WAIT lists them in its report; the lead adds them to the expected diff) |
| Not named by the spec (question 4) | `flowEditor.window.close`, `flowEditor.box.ok`, `flowEditor.box.cancel` (also the control box dialog's), `message.updateFiles`, `flowEditor.gate.open` (double-click on a Claim gate opens Module Setup, 16 S72) |
| The box dialog's own rows (question 3) | `flowEditor.box.set.label`, `flowEditor.box.set.activateOnPress`, `flowEditor.box.set.activateOnRelease` |
| Questions 9 and 10, answered a) | `flowEditor.binding.add` (a binding on an unbound control); `flowEditor.binding.moveEarlier`, `flowEditor.binding.moveLater` (a control's bindings) |
| Need no new id | the canvas right-click menu's rows (they run the ids above with their arguments); the Treat as question's answers (the shared question's `message.yes`, `message.cancel`) |

The 36 ids that go (13 S166, 16 S150), each removed by the group that removes its control: `bindings.action.delete`,
`bindings.action.open`, `keyboard.action.delete`, `keyboard.action.open`, `logical.action.delete`,
`logical.action.open`, `osc.action.delete`, `osc.action.open`, `bindings.row.addAction`, `keyboard.row.addAction`,
`logical.row.addAction`, `osc.row.addAction` (ROWS-QML); `editor.binding.move`, `editor.binding.remove`,
`editor.node.add.sibling`, `editor.node.move`, `editor.node.remove`, `editor.node.set.activateOnPress`,
`editor.node.set.activateOnRelease`, `editor.node.set.expanded`, `editor.pane.close`, `editor.pane.ok`,
`editor.pane.resize`, `editor.pane.set.closeAfterOk`, `editor.selector.add.action` (REMOVE, with the files);
`editor.bindingAction` (SHELL, `qml/open_ids.js`); `editor.reference.duplicate.action`,
`editor.reference.share.action` (REMOVE); `editor.mergeAxis.add.mergeAxis`, `editor.mergeAxis.rename.accept`,
`editor.mergeAxis.rename.cancel`, `editor.mergeAxis.rename.mergeAxis`, `editor.dualAxisDeadzone.add.deadzone`,
`editor.dualAxisDeadzone.rename.accept`, `editor.dualAxisDeadzone.rename.cancel`,
`editor.dualAxisDeadzone.rename.deadzone` (FORMS-QML). `set.axis.first`/`second` of both forms, the Chain's
`add.sequence`/`remove.sequence`, the Condition's `add.condition`/`remove.condition`, `editor.behavior.treatAs.*` and
`editor.hatDirection.set.*` stay.

### 3.12 Control API calls (API unless named)

| Call | Change |
|---|---|
| `bindings.list` | each row is a start: `{id (the start's id), device, device_name, mode, input, actions (box names in connection order), inherited_from?}` (13 S71) |
| `bindings.get {id}` | adds `boxes: [{id, kind, name, properties, place?}]` and `connections: [{id, from: {box, point}, to: {box}, order}]`; no `parent`, `selector`, `index` |
| `bindings.add` | adds a start with one box connected from it; answers the box's id too; `settings` that carry other actions is `bad_args` (13 S72) |
| `bindings.set {id, settings, note?, treat_as?}`, `bindings.remove {id}` | on a start or a box (13 S72): `set` through `set_box_settings`, `set_note`, `set_behavior`; `remove` of a start through `remove_start` (the boxes only it reaches go), of a box through `delete_boxes` (the boxes after it stay) |
| `bindings.move {id, to}` | orders a control's starts only, through `move_start`; `parent`, `selector` are `bad_args` naming the known ones; MCP `gremlin_bindings_move` takes `id`, `to`, `wait`; `gremlin-ctl` follows (answer 40) |
| `bindings.connect {from, point?, to?, action?, order?}`, `bindings.disconnect {id}` | new (13 S187, S188): one API journal step each, keeping the inputs and boxes it touched before and after (3.5: no removal rule, so a box left unreached stays through Undo and Redo); refusals as 3.5 with code `refused` |
| `actions.types {input?, details?}` | from the registry: adds `points`, `changes_value` in the JSON form of 3.4; Wait listed, Reference not; `can_create`, `why_not` as today |
| `health.list {check: loop}` | the loop check, `fix` "Open the Binding Flow Editor and route one connection through a Wait box, or remove it." (13 S74). HEALTH writes the check and adds it to `health::CHECKS`; `app/shell/info_calls.rs:228` reads its choices from `CHECKS`, so the call needs no line of its own |
| `profile.state` | `pane_open` is renamed `settings_open` (13 S68), true while `box_drafts_have_edits()` (3.5). CONVWIN writes the key in `app/shell/data_calls/profile.rs:45`; API renames the call environment's `pane_dirty` field to `settings_have_edits` (`app/shell/data_calls.rs:395`, `app/plugin_host/apply.rs:107`), reading the model, and `ui/plugins_port.rs`'s pane check goes (ROWS-BRIDGE) |
| `profile.load`, `profile.import` (CONVWIN, `data_calls/profile.rs`) | an old-layout file answers `failed` with "This file uses the old layout. Update it to open it." and never opens the window (13 S185) |
| `binding.explain` (RECORD) | the `PathRecord` of 3.7 (13 S147) |
| `profile.diff`, `history.diff` (HISTORY, `core/profile_diff.rs` and `app/shell/diff_calls.rs`) | name boxes and connections, never a place or an id; an old-layout file converted in memory first (13 S150) |
| `bindings.stats` (RECORD) | a binding is a start (06 S197) |

Every new call gets its MCP tool and its line on page 13 (the guard `control_api_guard.rs`; MAP checks the page).

### 3.13 The converter (CONVERT, `core/converter/`) and its window (CONVWIN)

All of it is one-time code, OT-8 (section 8). The converter has its own frozen table of the old list tags (it must not
use `usages::children_of`, which the registry replaces): axis-delta `positive-actions`/`negative-actions`, condition
`true-actions`/`false-actions`, double-tap `single-actions`/`double-actions`, dual-axis-deadzone
`output1-actions`/`output2-actions`, merge-axis, root and smart-toggle `actions`, split-axis
`lower-actions`/`upper-actions`, tempo `short-actions`/`long-actions`, chain `chain-N`, hat-buttons the compass names,
and `reference`. It finds each list by its tag, never by its place among the children (today's `children_of` gives a
Tempo's long list before its short one, `core/usages.rs:170`). Its tests check that every kind's points in the
registry match these old tags (true-actions to `true`, `chain-0` to `1`, and so on): that check is the converter's,
since only the converter knows the old tags (16 RB5).

```rust
// core/converter/mod.rs
pub struct Converted { pub text: String, pub kept: Vec<KeptByHand> }
pub struct KeptByHand { pub kind: String, pub places: u32 }  // "1 shared Tempo kept as 2 boxes (each keeps its own memory, as before)" (16 S297)
pub enum ConvertError { NotOldLayout, Unreadable(String), CheckFailed(String) }  // Display: the plain-words reason (16 S296)
pub fn is_old_layout_profile(text: &str) -> bool;       // by shape, not number (16 S279): `profile_xml::is_old_layout`
pub fn is_old_layout_pack(bytes: &[u8]) -> bool;         // its profile part has the old shape, whatever its number (3.1)
pub fn is_old_layout_recovery(json: &str) -> bool;       // its inner `xml` has the old shape
pub fn convert_profile_text(old: &str, new_id: &mut dyn FnMut() -> String) -> Result<Converted, ConvertError>;
pub fn convert_pack(old: &[u8], new_id: &mut dyn FnMut() -> String) -> Result<(Vec<u8>, Vec<KeptByHand>), ConvertError>; // writes pack number 3
pub fn convert_recovery(old: &str, new_id: &mut dyn FnMut() -> String) -> Result<(String, Vec<KeptByHand>), ConvertError>; // rewrites the inner `xml`
pub fn convert_snapshot(old: &InputSnapshot, new_id: &mut dyn FnMut() -> String) -> Result<InputSnapshot, ConvertError>; // History, in memory (16 S302); the old content in, the new out (3.5)
pub fn split_ids(kept: &Converted) -> HashMap<String /* old id */, Vec<String> /* every copy's id */>; // OSC rows (16 S311, S312)
pub fn same_meaning(old: &str, new: &str) -> Result<(), String>; // the check: same controls, kinds with their settings, outputs (16 S292)

// core/converter/plan.rs, run.rs, delete.rs
pub struct ConvertPlan { pub profiles: Vec<PlanItem>, pub configurations: Vec<PlanItem>, pub recovery: Vec<PlanItem>, pub osc: Option<PlanItem> }
pub struct PlanItem { pub path: PathBuf, pub shown: String /* "device · configuration", "autosaved" */, pub bytes: u64 }
pub trait ConvertFs {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>>;
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn remove(&self, path: &Path) -> std::io::Result<()>;
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()>;
    fn list(&self, folder: &Path) -> std::io::Result<Vec<PathBuf>>; // files under `folder`, every depth
    fn size(&self, path: &Path) -> std::io::Result<u64>;
}
pub trait ConvertPorts { fn fs(&self) -> &dyn ConvertFs; fn trash(&self, folder: &Path) -> Result<(), String>; fn now(&self) -> SystemTime; }
pub fn scan(data: &DataFolders, ports: &dyn ConvertPorts) -> ConvertPlan; // every folder `DataFolders` names, wherever its setting points (question 7)
pub fn single(path: &Path, ports: &dyn ConvertPorts) -> Option<ConvertPlan>;   // a file opened from elsewhere (16 S303)
pub fn zip_problem(plan: &ConvertPlan, zip: &Path, data: &DataFolders) -> Option<String>; // empty, not writable, inside the Old layout folder (16 S284, S285)
pub fn run(plan: &ConvertPlan, zip: &Path, ports: &dyn ConvertPorts, progress: &dyn Fn(Progress)) -> Report;
pub struct Progress { pub file: String, pub n: u32, pub of: u32 }
pub struct Report { pub converted: Vec<(PlanItem, Vec<KeptByHand>)>, pub failed: Vec<(PlanItem, String)>, pub zip: PathBuf, pub zip_bytes: u64, pub old_folder: Option<PathBuf> }
pub fn delete_old(report: &Report, ports: &dyn ConvertPorts) -> Result<(), String>;  // sends only the Old layout folder to the Recycle Bin (16 S299, S301)
pub const OLD_FOLDER: &str = "Old layout (before Binding Flow)";
```

`run` does, in this order, so a crash never leaves a file half written (16 S291) and a failed file stays in its place
(16 S296): write the zip of every original with its path under the data folder (part file, then rename), read it back
and check each entry's size (16 S287); then for each file: convert into a part file beside it, read the part file back
with the version 17 reader, run `same_meaning`; only when it passes move the original into `OLD_FOLDER` (keeping its
relative path) and rename the part file to the old name (16 S289). A failed file's part file is removed. No History
entry (16 S293). The converter writes only through the version 17 writer, never XML by string.

The window (CONVWIN): `qml/ConvertFilesWindow.qml`, window key `convert`, title "Gremlin-Platforms R2 1.1.0 - Update
your files for the Binding Flow Editor", no saved place (01 S265). Its object `ConvertFiles {}`
(`ui/convert_window_model.rs`, rules `ui/convert_window.rs`, program side `app/converter_host.rs`): properties
`files_json` (the headings with counts, 16 S277), `zip_path`, `zip_problem`, `can_convert`, `phase` (`list`,
`converting`, `report`, `cleanup`), `progress_text` ("<file>, n of m"), `report_json`, `cleanup_json`; invokables
`choose_zip(path)`, `save_zip_and_convert()`, `not_now()`, `show_zip_file()`, `delete_old_files()` (asks the second
question first), `keep_them()`. The start gate: `app/shell/start_steps.rs` lists old files before the last profile
opens; when there are any the profile opening becomes a continuation that runs when the window closes; a minimized,
tray or Windows start-up start waits and sets the tray tooltip "Your files need updating." (16 S281, 01 S264).

Files outside the data folder (question 7, a)): `scan` covers every folder `DataFolders` names (Profiles, the Device
Library, recovery copies, the modules folder that holds OSC's file), wherever its setting points
(`core/data_folder.rs:280,387`). A file under the data folder follows 16 S286 and S289 as written. A file in a folder
set elsewhere, and a last profile anywhere else, follow 16 S303: converted in its own place, its original into the zip
only, under the folder's name (`Profiles/…`, `Device Library/…`), no Old layout folder and no clean-up for it.

OSC rows (PACK writes the core part in wave 1; CONVERT writes such rows; OSC shows them in wave 2): a Feedback row's
source is today's `{kind: "action_state", device, input, action: "<id>"}` (`core/osc_files.rs:532-557`). A row the
converter made for a split box holds `actions: ["<id>", "<id>", …]` (two or more ids, every copy's id) in place of
`action`, never both, and is on when any of them is on (09 S158, 16 S311, S312). `core/osc_files.rs` `source_of` and
`clean_feedback` keep both forms (a list of fewer than two ids becomes `action`); `core/device_pack/apply.rs`
`feedback_moved` maps both.

### 3.14 Texts

Every on-screen and API sentence the stage needs, from the spec (spec numbers in brackets); where the spec gives only
an example, the form here is the contract's reading.

| Where | Text |
|---|---|
| refusals (3.5) | "Not connected: that would make a loop without a Wait box." (16 S24); "Not connected: Tempo takes a button, and X Axis is an axis." (16 S80); the self and already-gets forms in 3.5 |
| the profile is running (04 S49) | "The profile is running." |
| stale settings (16 S87) | "This input was changed while its action editor was open." |
| mode deleted under a dialog (05 S29) | "The mode X was deleted, so its action editor closed." |
| item doesn't fit (16 S190) | "<name> doesn't fit <control>: it takes <a button / an axis / a hat>." |
| old layout (16 S304, S305; 04 S25) | "This file uses the old layout. Update it to open it." with **Update Files…**; other versions "This profile is of version N; only version 17 can be read." |
| status bar (16 S63, S66, S112) | "View 100%", "Showing: T.16000M (4 controls)", "Showing: everything (3 devices, 2 modes, 80 bindings)", "Mode Default", "Last change: <name>", "Editing: <action> (OK is one Undo step)", "Last press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end" ("Last release", "Last move") |
| lanes and gates (16 S69-S74, S104) | "Mode <name>", "Mode <name> · inherits from <parent>", "Mode <name> · 12 of 74 bindings shown (the lane scrolls)"; "Mode: <name>" with "active", "not active", "active (inherited by <child>)"; "claimed: <device>", "not claimed"; "<controls> · inherited from <parent>", "they run <parent>'s paths above"; the false point "any other mode" (16 S46) |
| lights (16 S105, S108, S109) | "found: you pressed it"; "×3", "round 3"; "stopped here: <words>", "not run: another mode", "not run: paused" |
| loops and Wait (glossary row 284) | the loop frame's note "loops through the Wait box"; the Wait box's caption "200 ms · Hold" (the wait time and the Repeat word) |
| selecting by label (13 S170; the contract's reading) | "No box is named <label>."; "<n> boxes are named <label>." |
| settings title (16 S128) | "Tempo · T.16000M · Button 3 · Mode Default" |
| panel (16 S157, S159) | "Find an action or a flow...", "Fits: <control> (a button / an axis / a hat)", "Fits: any control", "Plain actions (n)" |
| rows (16 S118, S119, S121) | "+N more bindings", "… +N", "repeats"; hover "Double-click the row or press Enter to open it in the Binding Flow Editor." and the button **Edit in Flow Editor** |
| toolbar (16 S139) | caption **Flow Editor**, tooltip "Binding Flow Editor: build bindings as boxes and connections, and watch them work", glyph diagram-3 (share when the font lacks it) |
| Health (01 S269-S271) | **Loop without a Wait box**; hover "These boxes loop without a Wait box, so the profile leaves them out."; Why "These boxes make a loop with no Wait box in it, so the profile doesn't run them. Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it." |
| user log (16 S26) | "These boxes loop without a Wait box, so the profile leaves them out: <names> (<control>, Mode <mode>)." |
| update window (16 S277-S299) | title **Update your files for the Binding Flow Editor**; headings **Profiles (n)**, **Device Library configurations (n)**, **Recovery copies (n)**, **OSC (1)**; "Save the original files as a zip, in case you want to go back to an older version:"; `Gremlin Platforms old layout <date>.zip`; **Choose…**, **Save Zip and Convert**, **Not Now**; "All n files were converted and checked." (green); "The originals are saved in <zip path> (<size>)."; **Show Zip File**; "same controls, actions and outputs"; "7 of 9 files were converted and checked."; amber "1 shared Tempo kept as 2 boxes (each keeps its own memory, as before)"; "The old files are no longer needed by this version. Delete them to clean up?"; "They are in the zip above. Keeping them does no harm: this version never reads them again."; "n files · size · in your Gremlin Platforms data folder"; **Delete Old Files…** (red), **Keep Them** (main); "Delete the old files? n files (size) in Old layout (before Binding Flow) go to the Recycle Bin. They also stay in the zip at <zip path>." with **Delete** and **Cancel**; tray "Your files need updating." |

The two sentences at the top of the update window (16 S278) are CONVWIN's to write in the writing guide's form; the
lead shows them to the user at the picture compare.

### 3.15 Merge-only lines

Written by the lead at the merge of the group named, never by a group (each group's report names the lines it
needs). A line that adds a module comes with the merge of the group that creates the file; a line that removes one
comes with the merge of the group that deletes the file, in the same batch as the last of its readers (section 9).

| File | Adds | Removes |
|---|---|---|
| `core/lib.rs` | `pub mod action_registry;` (REG), `pub mod flow;` (FLOW), `pub mod flow_layout;` (LAYOUT), `pub mod converter;` (CONVERT) | `pub mod action_tree;` (READERS) |
| `core/flow.rs` | `mod of_profile;` (FORMAT) | |
| `core/profile_model/mod.rs` | `pub mod refusal; pub use refusal::Refusal; mod undo_list; mod undo_record;`, `#[cfg(test)] mod tests_undo;` and the fields `binding_undo`, `settings_open` with their `Default::default()` (UNDO); `mod flow_edit;`, `#[cfg(test)] mod tests_flow_edit;` (EDIT); `mod box_drafts;` and the field `box_drafts` (DRAFT). LOAD owns the rest of the file in wave 1 and writes its own `#[cfg(test)] mod tests_load;` | |
| `actions/lib.rs` | `pub mod registry; pub mod wait;` and the first line of `register_all`, `registry::install();` (REG); `wait::register(factory);` (WAIT) | `pub mod reference;`, `reference::register(factory);`, `pub mod plugin_table;` (LEAVES) |
| `ui/lib.rs` | `pub mod flow_editor_window; pub mod flow_editor_model;` (EDBACK); `pub mod convert_window; pub mod convert_window_model;` (CONVWIN); `pub mod action_kinds_model;` (FORMS-A) | `pub mod action_tree_editors;` (CONTROLBOX) |
| `N/ui/build.rs` (`QT_FILES`) | `src/flow_editor_model.rs` (EDBACK), `src/convert_window_model.rs` (CONVWIN), `src/action_kinds_model.rs` (FORMS-A) | `src/action_editor_reference_model_bridge.rs` (FORMS-A) |
| `ui/backends.rs` | `pub mod flow_editor;` (EDBACK) | |
| `ui/action_editors.rs` | `pub mod offered;` (FORMS-A) | `pub mod reference;` (FORMS-A) |
| `app/main.rs` | `mod flow_editor_host;` (EDBACK), `mod converter_host; mod recycle_bin;` (CONVWIN) | |
| `app/shell/program.rs` | install the `FlowEditorEnv` (EDBACK) and the converter host (CONVWIN) beside the Log Files host (`program/screens.rs:92` pattern) | |
| CARRY's test parents | `mod connections;` in `core/device_pack/tests/mod.rs` and `core/library_copy/tests/mod.rs`, `mod places;` in `core/history_profile/tests.rs`, `#[cfg(test)] mod tests_connections;` in `app/shell/data_calls.rs` (CARRY) | |
| `N/app/tests/data/action_ids.txt` | regenerated with `write_action_ids`; the diff must be exactly 3.11's added and removed ids plus Wait's `editor.wait.*` | |
| `test/golden_files/README.md` | the line of `profile/v17_sample.xml` (FORMAT; REG owns the file in wave 0) | |
| `Cargo.toml` files | none expected (`zip` is already a core dependency) | |

Lines not in this table belong to the file's owner: `mod wait;` in `actions/gmap_write/mod.rs` and the registrations
in `actions/validity.rs` (LEAVES, 3.4a); `mod graph;` in `core/wiring.rs` and the new test modules in
`core/wiring/tests.rs` (ENGINE); `mod rule;` and `mod tests;` in `actions/wait.rs` (WAIT); `pub mod action_tree;` in
`ui/profile_qml.rs` (CONTROLBOX); `pub mod reference_model;` in `ui/action_editor_models.rs` (FORMS-B); `mod pane;` in
`ui/binding_pages/control_layout.rs` (ROWS-RUST); the `#include` of the Reference bridge in `ui/action_editors.cpp`
(FORMS-A).

### 3.16 The pages' row calls (ROWS-RUST writes them, ROWS-BRIDGE exposes them, ROWS-QML calls them)

In `ui/binding_pages/control_layout/flow_calls.rs`, on the page
base every page shares:

```rust
pub fn edit_in_flow(&self, row: usize) -> String;            // JSON {device, control, mode} for Main.openBindingFlowEditor; "" for a group row
pub fn insert_kinds(&self, row: usize) -> String;            // JSON OfferedKinds (3.10a) for the row's input type
pub fn insert_item(&mut self, row: usize, tag: &str) -> String; // "" when done, else the refusal sentence; one step "Insert <action>" (16 S134)
```

The bridges (`ui/control_layout_model.rs`, and each page bridge that declares a pane call today; ROWS-BRIDGE) declare
them as `#[qinvokable]`
`fn edit_in_flow(self: &ControlLayoutModel, row: i32) -> QString`, `fn insert_kinds(self: &ControlLayoutModel, row:
i32) -> QString` and `fn insert_item(self: Pin<&mut ControlLayoutModel>, row: i32, tag: &QString) -> QString`; QML
calls them `editInFlow`, `insertKinds` and `insertItem` (cxx-qt's camel case, as `begin_pane` is `beginPane` today).
The row model gains the roles `paths` (`RowPaths` JSON, 3.9) and `hover` (3.9).

## 4. Groups

One block per group: model, files it creates (new), changes and deletes, the spec it implements, the tests it writes
(each fails on today's code, for the reason given; a test that holds today is marked "kept pin" and is paired with
one that fails), and its build class (section 5: H = compile-checked on the helper box after the merge, Q = needs the
PC's Qt build, P = Python or QML only, no compile). Every group also rewrites the old-layout XML inside the test files
it owns. A file passed between waves is named in section 2's table and in both blocks.

### Wave 0, foundations

**REG** (Sonnet; H). New: `core/action_registry.rs`, `core/action_registry/tests.rs`, `actions/registry.rs`,
`actions/wait.rs` (the declaration only; the file passes to WAIT in wave 1), `test/golden_files/action_registry.json`
(the frozen table core's unit tests read, 3.4). Changes: the 26 kept kind files under `actions/` (one `declaration()`
each; Chain's and Hat as Buttons' `names` functions in `chain.rs` and `hat_buttons.rs`; 20 of the files pass to their
wave 1 owner, section 2), `N/actions/tests/registry.rs` (rewritten against the registry; passes to GUARDS in wave 3),
`test/golden_files/README.md` (the new golden's line; passes to LEAVES in wave 1). The two pure moves were made before
wave 0 (84757a879, b61d36338): the test helpers of `actions/tempo.rs` are in `actions/tempo/test_util.rs` and the tests
of `actions/validity.rs` in `actions/validity/tests.rs` (both pass on in wave 1: to TIMED and to LEAVES). It does not
touch `N/actions/tests/common/mod.rs` (LEAVES). Spec: 16 S47, S48, S49, S50 (declarations); 05 S3. Tests: every
builder tag has a declaration and the reverse (fails today: no registry); `declarations()` equals the golden table
(fails: no registry); each kind's `point_names` are those of 3.4's table, Chain's from `steps` and Hat as Buttons' from
`button-count` (fails: no registry); Wait is declared under Logic and Timing (fails: no Wait); `runs_while_paused`
only for pause-resume and load-profile; `has_feedback_state` only for smart-toggle and tempo. The two-way tag test is
in the actions crate (`N/actions/tests/registry.rs`), whose tests are not run at checkpoint A (section 9): it would fail
there (Wait has no builder yet, Reference and Root no declaration) and passes at checkpoint B, once WAIT and LEAVES are
merged.

**FLOW** (Opus; H). New: `core/flow.rs`, `core/flow/{xml,graph,places}.rs` and their tests. Not
`core/flow/of_profile.rs` (FORMAT). Spec: 16 S1 (graph side), S2, S7 (graph side), S19, S20 (order), S24 (the rule),
S25-S27 (finding loops, no hang), S97 (strip); 06 S200. Tests: connections read back in file order with numbers from 1
and no gaps after a removal; on a `<binding>` element a `<connect>` with no `point` reads as `out` and
`add_connection` writes none; `would_loop_without_wait` true for A→B→A and false through a Wait; `loops_without_wait`
on a three-box loop lists its boxes; `reach` on a looped graph ends and lists each box once; `strip_places` leaves
settings and connections. Graphs are built by hand with `FlowGraph::from_parts`. All fail today: the module doesn't
exist.

**FORMAT** (Opus; H). Changes: `core/profile_xml/{mod,read,write,tests}.rs` (split before wave 0, f23688c6c): the
version 17 reader and writer (3.1, 3.2), with `is_old_layout`; `core/error.rs` (`OldLayout`);
`core/device_pack/xml_error.rs`. New: `core/flow/of_profile.rs` (`FlowGraph::of`, 3.2; its `mod` line is merge-only),
`test/golden_files/profile/v17_sample.xml` (hand-written, every kind of child; its line in the
golden files' README is merge-only, 3.15: FORMAT's report gives the line). Every old-layout branch carries
`ONE-TIME (OT-8)` (section 8). Spec: 16 S3, S5, S279 (the shape test); 04 S1, S14, S25, S31, S68, S69; 09 S48. Tests:
a version 17 round trip keeps boxes, connections with their order, places and lanes byte-for-byte; an unknown kind
keeps its connections and place (16 S5); versions 14, 15, 16 and a file holding `<action-configuration>` give
`OldLayout` with the sentence; version 18 gives "only version 17 can be read"; the writer writes version 17 and no
`<root-action>`; a start with no connection and no box naming it in `<lane binding>` is not written (04 S68). All fail
today (version 16, lists).

**UNDO** (Opus; H). New: `core/profile_model/refusal.rs` (`Refusal`, `PROFILE_RUNNING`, 3.5),
`core/profile_model/undo_list.rs`, `core/profile_model/undo_record.rs`, `core/profile_model/tests_undo.rs`. Changes: `core/profile_model/load.rs` (the edit lock's place pass, 184-200 only;
the file passes to LOAD in wave 1). Its `mod` lines and the two `ProfileModel` fields are merge-only (3.15). Spec: 16
S84 (Undo greyed), S88, S89, S90, S91, S93 (model), S96 (a move is one step); 04 S49, S103; 05 S35, S36, S37, S40; 06
S83, S104. Tests: 51 steps keep the newest 50; a new step clears Redo; a step naming a deleted mode is dropped; a page
step undone calls that page's registered restore with its `before` and Redo with its `after`, and a step whose page
has no restore is dropped; while locked a Move step records, undoes and redoes, a Wiring step is refused with "The
profile is running.", and an OSC feedback page step (`passes_lock`) undoes; with `set_settings_open(true)` neither
Undo nor Redo runs; a change to nothing makes no step. All fail today: there is no profile-owned list.

**TESTKIT** (Sonnet; H). Changes: `actions/testkit.rs`, `actions/props.rs` (the test builders `root`, `holder` become a
start with connections and a test box with points), `core/wiring/tests.rs` (the helpers `action`, `root`, `profile`,
`recorder`; the file passes to ENGINE in wave 1, which adds its `mod` lines). Spec: none (test support). Tests: none of
its own; its builders write version 17 (3.1). It changes only helper code, so every test in the crates that uses it
moves to the new layout at once.

**HELP** (Sonnet; P). New: `qml/help/binding_flow_editor.js` (the window: menus, panels, connections, order, loops
through Wait, moving boxes while the profile is running, the live layer, keys), `qml/help/update_files.js` (the update
window), `qml/help/flow_action_kinds.js` (the kinds' topics split out by subject so `device_bindings_actions.js`, 1135
lines, stays well under 1,500: Wait, the Condition's mode test, Merge Axis and Dual Axis Deadzone without pick lists,
the ten forms without lists). Changes: `qml/help/index.js`, `qml/help/device_bindings_actions.js` (rewritten: Edit in
Flow Editor and Insert for Add Action, no Reference topic), `getting_started.js`, `home_devices.js`,
`logical_device.js`, `osc.js`, `options_profile.js` (their "Add Action" lines). Not `tools.js` (1099). Spec: 05 S11; 16
S56 (names: Binding Flow Editor, Flow Editor only on the button and in Edit in Flow Editor, never "Flow window").
Tests: the Help guards (`test_help_*.py`, `test_checkbox_words.py`) keep passing; a new check in
`test/unit/test_help_binding_flow.py` that every new topic is in the index and no Help text says "Add Action" or "Flow
window" (fails today: the topics don't exist and the old text says Add Action).

### Wave 1, engine, model, layout, converter core, core readers

The kind files REG gave a `declaration()` in wave 0 pass to the groups below: keep REG's `declaration()` as merged
and report any fact you change.

**ENGINE** (Opus; H). Changes: `core/wiring.rs`, `core/wiring/{factory,runtime,dispatch,callbacks,actions,context}.rs`,
`core/wiring/tests.rs` (passed from TESTKIT: its new `mod` lines). New: `core/wiring/graph.rs` and
`core/wiring/graph/{build,run,pause}.rs` (split by subject, each well under 1,500),
`core/wiring/tests/{graph,order,pause_path,loops}.rs`. Changes its tests: `core/wiring/tests/{build,dispatch,modes,
context,monitor,run_timers,logical,state,virtual_buttons}.rs`. `core/wiring/callbacks.rs` and `core/wiring/tests/monitor.rs:70` call `health::action_name` and switch to `action_registry::shown_name` (3.4; HEALTH deletes the function in batch 7, after ENGINE's batch 4). It owns every observer call site in its files, the
`note_step_*` calls, the round numbering, the property travel and the axis rate window (3.6, 3.7); it is merged with
RECORD in one batch. Spec: 16 S5 (an unknown box runs nothing), S10, S12, S13, S19, S22, S26, S28, S40, S42 (the mode
reaches `current_mode`), S43 (engine side); 06 S20, S30, S35, S36, S38, S94, S94a, S100, S104, S198, S199, S203
(the rate window); 05 S80, S81, S95, S99, S101. Tests: a box reached by two connections runs twice in connection order
(fails: today each place has its own copy); two controls feed one box and share its memory (fails: per-place copies);
a failing box on one connection doesn't stop the next connection (fails: one catch per binding); a loop without Wait
leaves out only its boxes and writes the one log line (fails: the whole build fails at depth 64); while paused only the
path to a Pause and Resume box runs (fails: the whole sequence runs); a property set by a Condition reaches a Map to
vJoy two boxes on, and survives a Tempo's timer (fails: properties live inside one sequence today); a wiring built with
`ObserverSet::Own` reports nothing to the Run's registry (fails: one static registry); kept pin: a release after a
mode change reaches the boxes the press went through (rewritten from
`a_release_after_a_mode_change_reaches_the_press_mode`).

**RECORD** (Opus; H for core, Q for the app files). Changes: `core/wiring/{path_record,observe,binding_stats}.rs`
(split `path_record.rs` by subject into `path_record/{record,explain,line}.rs` when it passes 1,100), their tests,
`app/shell/path_calls.rs`, `app/shell/bstats_calls.rs`, `app/session_record.rs`, `app/test_mode/live.rs`. It switches `core/wiring/path_record.rs:552` from `health::action_name` to `action_registry::shown_name` (3.4; HEALTH deletes the function in batch 7, after RECORD's batch 4). It owns the
types and functions of 3.7; the call sites in `runtime.rs` and `dispatch.rs` are ENGINE's (same merge batch). Spec: 06
S196, S197, S201, S202 (registry side), S203 (the observer's rate); 16 S107-S112, S114 (record side); 13 S147. Tests:
a press through Condition and Tempo records each box with the connection it came in on and took (fails: the record is
flat strings); a Wait loop gives one record per round marked `round` (fails: no Wait); an observer added to a second
`Observers` never hears the Run (fails: one static registry); a path observer with `axis_rate` 10 gets at most one
record per 0.1 s and the last value after the window (fails: every axis event today); kept pin: with nothing wanted no
record is built and nothing is allocated.

**COND** (Opus; H). Changes: `actions/condition.rs` (from REG), `actions/condition/tests.rs`,
`actions/gmap_write/condition.rs`. New: `actions/condition/mode_test.rs` (+ `mode_test/tests.rs`) and the mode test's
unfinished rule in its own file, `actions/condition/mode_rule.rs` with `finished` (3.4a; LEAVES registers it), and in
`mode_test.rs` `pub fn point_label(action: &Element, point: &str) -> Option<String>` ("any other mode" for the false
point of a Condition whose only test is the mode test, 16 S46; EDBACK calls it for `chart_json`). Its `explain` takes
the new signature (3.6). Spec: 16 S18 (points), S41, S42, S43, S44 (an empty test is unfinished), S46
(the label); 05 S80a, S195; 06 S46. Tests: a mode test with two modes is true in either and false in a third; a mode that inherits
Default doesn't count as Default; the release goes to the point the press took after a mode change; an empty mode list
is unfinished. All fail today (no mode test).

**TIMED** (Sonnet; H). Changes: `actions/{tempo,double_tap,smart_toggle}.rs` (from REG), `actions/tempo/test_util.rs`
(from REG's move), `actions/gmap_write/{tempo,double_tap,smart_toggle}.rs`. The shared runtime helpers in `tempo.rs`
that read lists (`run_all`, `slot`, `Children`) go; `read_activation`, `required_float`, `seconds` and `truthy` stay
for Chain. The test helpers keep their names and signatures except `ids(tag, ids)`, which becomes
`connects(point: &str, to: &[&str]) -> String` (the `<connect>` children of one point), and `root(id, children)`,
which becomes `start(id: &str, to: &[&str]) -> String` (a `<binding>` whose `out` connects to `to`); SHAPES codes
Chain's tests against these names. `explain` in `tempo.rs` takes the new signature. Spec: 16 S10, S11, S14 (one memory,
fed by two controls); 06 S198, S30; 05 S90, S91. Tests: two controls flip one Smart Toggle (fails: two copies today);
a Tempo fed by two controls has one timer (fails); timers emit along `short` and `long` (fails: no points today);
kept pin: no timer fires after Stop.

**SHAPES** (Sonnet; H). Changes: `actions/{chain,hat_buttons,axis_delta,split_axis,merge_axis,dual_axis_deadzone,
response_curve,axis_sensitivity}.rs` (from REG) and `actions/axis_common.rs`, their tests,
`actions/gmap_write/{chain,hat_buttons,axis_delta,split_axis,merge_axis,dual_axis_deadzone}.rs`. Chain reads its step
count from `steps` (3.1) and its tests use TIMED's `tempo::test_util` names; `hat_buttons.rs`' `explain` takes the new
signature. Spec: 16 S16, S17, S18, S23 (the point count from settings), S48; 05 S56, S89, S120, S152, S192. Tests: a
Response Curve's out connection gets the changed value and a box beside it the value as it came (fails: today the list
passes the changed value on); a Chain of `steps` 3 has points 1-3 and keeps an empty step; Hat as Buttons 4-way has
five points; a new Merge Axis is its own box (no reuse).

**WAIT** (Opus; H, and P for the form). Changes: `actions/wait.rs` (from REG: the run object). New:
`actions/wait/{rule,tests}.rs` (`rule.rs` holds `finished` and `template`, 3.4a), `actions/gmap_write/wait.rs` (`DONE`,
`write`), `N/actions/testdata/gmap_in/wait.xml` and `N/actions/testdata/gmap_out/wait.json`,
`action_plugins/wait/WaitAction.qml` (wait time in ms, at least 10; Hold / Count / Toggle, greyed when the box is on
no loop, from the form's `property bool inLoop`, which EDFRAME sets from `edit_box`'s `in_loop`). Merged before LEAVES
(section 9). Spec: 16 S29-S39; 05 S90, S91, S92, S190; 06 S20, S30, S36 (Wait goes on), S38 (Hold release), S65,
S94a. Tests, all on the fake clock and all failing today (no Wait): a plain delay; Hold rounds until the starting
control's release, also after a mode change; Count N rounds in all; Toggle ends on the next press; a press while Hold
runs is ignored, while Count runs is queued; a round that doesn't get back ends the loop; Stop ends every loop and no
Wait timer fires after; while paused a running loop goes on, a new press is dropped and the Hold release still ends
it; a round continues the Logical Device chain so a held loop never reaches 8 hops; 9 ms is refused.

**LEAVES** (Sonnet; H). Changes: `actions/{pause_resume,load_profile,change_mode,map_to_keyboard,play_sound,
run_command,send_osc,text_to_speech}.rs` (from REG), `actions/action_feedback.rs` (off `action_tree`, onto the
registry), `actions/validity.rs` and `actions/validity/tests.rs` (from REG's move: names from the registry; the
`reference` and `root` rules and templates out; Wait's rule and template and the mode test's rule registered, 3.4a),
`actions/macro_action/tests.rs` (its old-layout XML), `actions/unplug_tests.rs`, `actions/map_to_vjoy/tests.rs`,
`actions/gmap_write/mod.rs` (`TAGS` from the registry; `mod wait;` and its writer line; `mod reference;` and
`mod root;` out), `N/actions/tests/common/mod.rs` (`ACTION_TAGS`: no `reference`, `wait` added),
`N/actions/tests/gmap_write.rs`, `N/actions/tests/plugin_link.rs`, `N/actions/tests/pack_refs_types.rs` (`NAMES_NOTHING`, `:33-49`: `wait` in, `reference` and `root` out, or `every_action_type_says_whether_it_names_something` fails once `TAGS` comes from the registry), `test/golden_files/README.md` (from REG: the
`plugin_table_expected.json` line out). Deletes: `actions/plugin_table.rs` and
`test/golden_files/plugin_table_expected.json`, `actions/reference.rs`, `actions/gmap_write/reference.rs`,
`actions/gmap_write/root.rs`, `N/actions/testdata/gmap_in/reference.xml` and `gmap_out/reference.json`,
`N/actions/testdata/gmap_in/root.xml` and `gmap_out/root.json`. Merged after COND and WAIT. Spec: 16 S15, S47, S49,
S131 (actions crate); 05 S3, S95; 06 S36 (the flag). Tests: `N/actions/tests/gmap_write.rs` covers every registry tag
(fails: Wait has no writer today); Pause and Resume and Load Profile are the only kinds that run while paused (16 S49;
fails: no registry flag, today `always_execute`).

**EDIT** (Opus; H). New: `core/profile_model/flow_edit.rs`, `core/profile_model/tests_flow_edit.rs`. Changes:
`core/profile_model/{library,actions,inputs}.rs` (the list API goes: `insert_action`, `remove_action`,
`move_action`, `container`, `with_container`, `child_ids`, `is_container`, `container_mut`, `container_ids`,
`clear_containers`, `child_behavior`; `reachable` becomes `FlowGraph::reach`; `bind_behavior` follows S6; `new_root`
goes; `add_binding` becomes `add_start`, `remove_binding` `remove_start`, `insert_binding` goes to the snapshots,
`set_virtual_button` takes a start; `release` goes and `drop_inputs` follows the one removal rule, 3.5). Spec: 16 S1,
S2, S6, S7, S8, S9, S15 (Duplicate), S20, S21, S24, S44, S96; 04 S43, S44, S46, S70, S71, S72, S76, S108; 05 S46, S47,
S48 (Delete actions… as `remove_start`), S71, S144, S164; 13 S72 (the start operations), S188 (a box left unreached
stays). Tests: each refusal of 3.5 with its exact sentence (fails: no connections today); a refused connection changes
nothing; deleting a box removes its connections and leaves the boxes after it with a lane (fails); disconnecting the
last connection into a box keeps the box with its `<lane>` (fails: today `release` deletes it); `remove_start`
removes the boxes only it reaches and keeps a box another start reaches; `move_start` changes `n`; Duplicate copies
settings and no connections; Move Earlier on the first is a no-op; a mode rename reaches a mode test and a lane.

**DRAFT** (Opus; H). Changes: `core/profile_model/{library_ops,snapshots}.rs`, `core/profile_model/tests_ops.rs`. New:
`core/profile_model/box_drafts.rs` (the box drafts, `box_drafts_have_edits`, `DraftId::number` and `from_number`,
`item_input` and `draft_box`, 3.5).
Deletes: the pane drafts and every function 3.5 lists as going with the pane. `put_input` removes nothing; the
snapshot carries the boxes of 3.5. Spec: 16 S23 (the commit removes the points that went), S53, S87 (the rule), S98;
04 S9, S11, S12, S73, S74; 05 S21, S22, S26, S27, S34, S41, S62, S63, S65, S66, S194 (the stale OK); 13 S68 (the
"has edits" fact). Tests: moving a box while its draft is open and then OK succeeds (fails today: the fingerprint
holds every attribute); a settings change to the same box from elsewhere makes OK refused with the sentence; OK with
nothing changed makes no step; a Chain draft from `steps` 3 to 2 removes point 3's connections in the same step
(fails: no points today); `box_drafts_have_edits` is true only after a draft's settings change; a snapshot carries
boxes, connections, places and a box whose `<lane binding>` names the input's start, and `put_input` of it removes
nothing (fails: `put_input` calls `release` today); `item_input` of a box draft gives the input of the first start
that reaches the box, and None for a box with only its lane (fails: no box drafts).

**LOAD** (Sonnet; H). Changes: `core/profile_model/{load,validity,mod,modes,saved}.rs` (`load.rs` from UNDO, except
the lock lines UNDO wrote; `mod.rs` except the merge-only lines of 3.15), `core/profile_model/tests.rs`. New:
`core/profile_model/tests_load.rs`. `modes.rs` calls EDIT's `rename_mode_in_mode_tests` and
`forget_mode_in_mode_tests`. Spec: 16 S3 (load), S5, S25 (it opens; Health reads the loops through `FlowGraph`), S27,
S44 (mode rename and delete reach the mode test), S293 (opening doesn't mark the profile changed); 04 S22 (model side), S25, S26, S32, S105; 05 S64, S67, S69, S107.
Tests: a file with a loop without Wait loads and `FlowGraph::of` lists the loop (fails: the old reader has no loops);
a connection to a missing box is left out and told once; an old-layout file fails with `OldLayout` and the open
profile stays as it was; opening a version 17 file doesn't mark it changed.

**LAYOUT** (Opus; H). New: `core/flow_layout.rs`, `core/flow_layout/{lanes,order,arrange,tests}.rs`. Spec: 16 S99,
S100, S101 (geometry), S102 (the numbers), S103 (counts for culling), S104, S121 (the hover's `Shown::Binding`).
Tests: the same profile laid out twice gives equal places; a placed box keeps its place; boxes go left to right by
depth from the control; Tidy Selection moves only the selected; `Shown::Binding` lays out one start's boxes only; a
fixture of 500 bindings lays out under a test figure the lead proposes to the user (16 S103 note). All fail today: no
layout code exists.

**CONVERT** (Opus; H). New: `core/converter/{mod,detect,old_reader,convert,memory_split,check,originals_zip,plan,run,
delete}.rs` and `core/converter/tests/` with `core/converter/testdata/` (old-shape fixtures copied from today's, kept
only here), `N/core/tests/convert_fixtures.rs` (an `#[ignore]` tool test the lead runs once to convert the test data,
section 6), `test/unit/test_one_time_code.py`. Changes: `claude/todo.md`, the new section "One-time code" only (OT-8,
section 8). The old-list table, the Tempo order, the Chain's `steps` and the folders outside the data folder are as
3.1 and 3.13 say. It moves the old root action's `plugin-command` property onto the start as the attribute `plugin-command` (3.1; pending question 20 a)). Spec: 16 S279, S286, S287, S288, S289, S290, S291, S292, S293 (no History entry), S296, S297, S302
(the in-memory API), S306 (recovery carrier), S307-S314; 04 S25 (converter part), S94. Tests: every old fixture
converts and `same_meaning` passes; a shared Tempo and a shared Condition become one box per place and a shared Map
to vJoy one box with several connections in (fails today: no converter, and so for all); a Reference becomes a
connection or a copy; versions 14, 15 and 16 convert; a pack is found by its shape, also with no number or number 2;
every kind's registry points match the old list tags; a damaged zip stops before any move; a failing file stays in
place; a profile in a Profiles folder set outside the data folder is converted in its own place and zipped under
`Profiles/`; the split ids come back for OSC rows; the guard fails on a `ONE-TIME (OT-n)` comment with no entry (fails
today: the guard doesn't exist).

**SUMMARY** (Opus; H). Changes: `core/binding_summary.rs`, `core/binding_text.rs`, `core/library_contents.rs`, the
tests and testdata of `core/binding_summary/`. New: `core/binding_summary/path.rs`, `core/binding_summary/gates.rs`
(3.9). Spec: 16 S70, S71, S73, S75 (the gate texts), S116, S117, S118, S119, S120 (data), S122; 05 S16, S17, S45
(marks on tags), S138, S142; 10 S79. Tests: one plain output gives `plain` and no tags; a Tempo fork names short and
long; a join meets at one output; a Wait loop gives `repeats`; four bindings give three paths and `more` 1; eight tags
fold after six; `gates` says "claimed: <device>" and "not claimed" and the Mode gate's three states, and gives no
Claim gate (`claim` None) on a path whose outputs are all Xbox outputs. All fail today (rows read lists; no gates).

**READERS** (Sonnet; H). Changes: `core/{usages,usages/actions,action_analysis,action_write,auto_mapping,binding_edit,
rules,bound_unclaimed,doctor_profile,device_sounds,pack_refs,mode_notice}.rs`, `core/search_index/profile_rows.rs` and
their tests, `N/actions/tests/auto_mapping_golden.rs`. Deletes: `core/action_tree.rs` and `core/action_tree/` (its
tests and testdata), after switching its core reader `core/action_analysis.rs:18` (LEAVES switches
`actions/action_feedback.rs:28` and is merged first); its `pub mod` line goes at READERS' merge (3.15). It keeps the
fields of `search_index::SearchRow` and `binding_edit::RowRef` and the signatures of `binding_edit`'s public functions
(`remove_binding(model, env, row)`, `change_vjoy_target`, `link_file`, `undo`, `describe`): `binding_index` is the
start's place (`n - 1`) and `path` the box ids from the start in reach order, so their ui callers
(`ui/backends/{binding_edits,search}.rs`, `ui/health_window.rs`, `ui/search_model.rs`, `ui/search_window/`),
which no group owns (`ui/backends/health.rs` is HEALTH's), need no change; a field that must change goes to the lead first. `usages::reached_boxes(profile, start) -> Vec<BoxId>` (the boxes in `FlowGraph::reach` order) replaces `children_of`, `leaf_actions` and `walk_actions`, which are deleted; their callers (SUMMARY's and the wave 2 owners') switch at the merge; `collect_leaves` keeps its shape; `read_action_ids` and `action_ids_node` are deleted (SHAPES and LEAVES are told at the merge). `RowRef.path` is box ids; `Usage.path` and `SearchRow.path` are names. `PackRef::Mode` is given for each mode a mode test lists. The list of wrapper kinds (Chain, Tempo, Condition, Double Tap, Smart Toggle, Description) stays in READERS with a guard test (follow-up: move it into the registry). `core/search_index/profile_rows.rs:55` reads the plugin link from the start (3.1; pending question 20 a)). Known gap, not built: a mode test is not yet a "use" of its modes in Who uses what (it needs a role: a spec question for later). Spec: 16 S4
(Search's text, Auto Mapping, Search's fix), S27 (seen-sets); 06 S200; 01 S164; 08 S90, S95, S98. Tests: Search's
binding text and the axis row's warnings finish on a looped file and count each box once (fails: `extract_sequences`
and `leaf_actions` have no seen-set); Auto Mapping writes a start with a connection.

**HEALTH** (Sonnet; H for core, Q for app, P for QML). Changes: `core/health.rs` (`action_name` out, merged after
every reader's owner; the loop check added to `CHECKS`), `app/search_health.rs` and its tests, `ui/backends/health.rs` (the loop findings are merged there, at `:214`), `app/main_health.rs` (the toolbar count adds the kind "loop"), `qml/DialogHealth.qml`.
New: `core/health/loops.rs` (+ tests): `health::loops::loop_lines(profile) -> Vec<LoopLine>` (loop findings are profile-level: it reads `FlowGraph::of(profile).loops_without_wait()` with each loop's control and mode) and `health::loop_findings(&[LoopLine])`; `compute(rows)` is unchanged. The Why text (01 S271) and the fix text (13 S74) are two texts, each as written. Spec: 16 S25, S148; 01 S197, S269, S270, S271, S272; 13 S74 (the check and its
`fix`). Tests: a loaded loop gives one **Loop without a Wait box** line naming the boxes and counts in the toolbar
number (fails: no check); a source check that the line's Open in `DialogHealth.qml` calls
`Main.openBindingFlowEditor(device, control, mode)` (SHELL writes that function in wave 2; E2E opens it for real);
other lines open the page.

**HISTORY** (Sonnet; H for core, Q for app). Changes: `core/{history_profile,profile_diff,recovery}.rs` and the
`core/history_profile/` files, `core/history/restore.rs`, `core/history/describe_text.rs` (it reads
`<action-configuration>` and `<root-action>` today, `:197-198`, so a version 17 entry would read "No actions."),
`app/history_host.rs`, `app/profile_host.rs` (only `record_save`'s skip and
the recovery-copy check), `app/shell/diff_calls.rs` and its tests (`profile.diff`, `history.diff`). `core/library/{record,history_search}.rs` stay unchanged (still HISTORY's). `strip_places_text` (3.3) is the compare in the recovery copy's `tick_copy`, in `profile_host`'s `before != text` and in `record_save`. History describes a Wait return as in 08 S30 (the loop-back mark); `profile.diff` lists boxes by reach index, with no ids and no places; the restore message names "<device> <control> in <mode>" for each other control that reaches a restored box. Spec: 16 S97,
S302, S306; 08 S2, S3, S15, S30, S40, S141, S142, S143, S144, S145, S146; 04 S94, S104; 13 S150. Tests: a save in
which only places changed records no entry (fails: History keeps every attribute but `id`); `profile.diff` never
reports a moved box; a version 17 entry is described by its boxes, each once, not "No actions." (fails: the old tags);
an old entry shows Before and After converted in memory; restoring an old input puts it back in the new layout; a move
writes no recovery copy.

**PACK** (Opus; H). Changes: `core/device_zip/{collect,wires,actions,build,setup}.rs`, `core/device_pack/{wires,files,
apply,read,plan,undo}.rs`, `core/device_pack/export/` and its tests, `core/stores.rs` (`GMAP_VERSION` 3 and the read
checks only), `core/osc_files.rs` (`source_of` and `clean_feedback` only; the new code goes in a new
`core/osc_files/feedback_source.rs`, since the file has 1306 lines) with `core/osc_files/testdata/cleaners.json`,
`app/pack_owners/xi_fix_x4_tests.rs`, their tests and testdata. The pack rule of 3.1 (by shape, through
`is_old_layout`). Spec: 16 S97 (packs), S303 (the pack reader's old-layout answer), S311, S312 (the row forms); 08 S49,
S55, S60, S64, S68, S69, S70, S71, S121, S124, S132, S148, S151; 04 S72; 09 S158 (`feedback_moved`, the row forms).
Tests: an exported pack carries boxes, connections and places, and an import gives new ids with places kept (fails:
lists today); a pack with old lists is the old layout whatever its number, and a pack of number 2 with no bindings
reads (fails: number checks today); a Feedback row with `actions` of two ids survives `clean_feedback` and
`feedback_moved` (fails: one `action` today); kept pin: a reader of number 2 refuses a pack of number 3 (the golden
check).

**LIBRARY** (Sonnet; H for core, Q for app and ui). Changes: `core/library_copy/*`, `core/library_profiles.rs`,
`core/library_contents/canon.rs`, `core/library/{importing,setups,doc}.rs`, `core/imported_setup/tests.rs`,
`app/library_owners.rs`, `app/library_owners/*`, `app/library_store*.rs`, `app/imported_setups/tests.rs`,
`app/library_wiring/tests.rs`, `ui/device_library_window/slots.rs`. `app/library_store*.rs` means `app/library_store.rs` and `app/library_store/`. `canon` keeps `Actions::binding(&Binding, curve)` (`curve` = the id of the box the start's connection leads to; LIBRARY tells SUMMARY at the merge) and `Actions::action(id, above)`; an old-layout configuration is refused with `OLD_LAYOUT_SENTENCE` alone; `tidy()` drops `source.actions` (the list) as it drops `source.action`. Spec: 16 S97 (Library), 08 S147; 10 S79, S82, S85,
S86 (reader side), S87. Tests: Save Configuration then Restore keeps boxes, connections and places; "Edited since
saved" ignores a moved box (fails: canon keeps attributes); an old-layout configuration is not made active.

### Wave 2, editor and live layer, control API, forms, pages and ways in, converter window

**EDBACK** (Opus; Q). New: `ui/flow_editor_window.rs` and `ui/flow_editor_window/{setup,chart,status,library_panel,
lights,tests}.rs`, `ui/flow_editor_model.rs`, `ui/backends/flow_editor.rs`, `app/flow_editor_host.rs` and
`app/flow_editor_host/{env,live}.rs`. Changes: `ui/device_map/options.rs` (only the two panel ids' defaults, if
`clean_side` needs them, 3.10). All the editor's texts are made here: the lane titles (16 S69), the inherited chip
(S74), the false point's "any other mode" (S46, through COND's `condition::mode_test::point_label`), the status bar; the gate texts come from
SUMMARY's `gates`. Spec: 16 S46, S54, S55, S61, S62, S63, S65, S66, S69, S72 (the Claim gate opens Module Setup), S74,
S77, S80, S84, S86, S88 (the editor's side), S92, S93, S94, S95, S96, S97, S99-S106, S107-S114 (data and the
observer), S135 (the offered order), S153 (Plain actions), S156, S157, S158, S159, S160, S161 (no (i) in stage 1),
S167, S189, S190, S199, S200, S202, S203, S210 (stage 1 part); 05 S194 (the editor follows); 06 S202, S203 (client);
13 S161, S162, S168-S177 (stage 1 part), S175. Tests (no Qt, on the rules): the status texts of 3.14; Fits follows the
shown control and the toggle holds across picks; a refused connection sets `refusal` and makes no step; Undo is
greyed while settings are open and, while the profile is running, unless the newest step is a move; opening the window
registers one observer and closing it removes it (fails: no window; kept pin: with no window open none is
registered); `select_box_by_label` with two boxes of one name answers the sentence; `press_found` sets `found_json`.
All fail today: the window doesn't exist.

**EDFRAME** (Opus; P, and Q for the two Rust tests below). New: `qml/WindowBindingFlowEditor.qml` (under 700 lines), `qml/FlowMenuBar.qml`,
`qml/FlowStatusBar.qml`, `qml/FlowSetupPanel.qml`, `qml/FlowLibraryPanel.qml`, `qml/FlowBoxSettings.qml` (loads a
box's form by `form`, sets the form's `inLoop`, shows the title, OK and Cancel, not modal; the box's label and Activate
on press / release per question 3), `qml/flow_actions.js` (the window's declared actions, 3.11). Changes:
`qml/SidePanel.qml` and `qml/ShortcutsWindow.qml` per question 5, with the two Rust tests that read the side panel's
QML at compile time, `ui/side_panel_state_qml_tests.rs` (`:60-61`, `SidePanel.qml` and `DeviceMapSidePanels.qml`) and
`ui/qml_text_tests.rs` (`:19`), where the rewording reaches what they cut out. The last filter and Follow Presses go
in the window memory. Spec: 16 S54-S60, S62, S64, S65, S66, S83, S84, S85 (opens the control box dialog), S86, S92, S94, S127, S128,
S157, S158, S159, S160, S161; 01 S57, S66, S261; 05 S26, S28, S29, S30, S32, S189, S194 (not modal); 06 S84; 09 S195,
S196. Tests: `N/app/tests/window_audit_flow.rs` (new; opens the window through `tools.bindingFlowEditor` and reads it
clean: fails today, no window) and a source check that every menu row and button has its id of 3.11.

**EDCANVAS** (Opus; P). New: `qml/FlowCanvas.qml`, `qml/FlowLane.qml`, `qml/FlowBox.qml`, `qml/FlowConnection.qml`,
`qml/FlowGate.qml`, `qml/FlowInheritedChip.qml`, `qml/flow_hit.js`, `qml/flow_select.js`, `qml/flow_zoom.js`,
`qml/flow_cull.js`, `qml/flow_drag.js`, `qml/flow_lights.js`, `qml/flow_find.js` (Press to find, 3.10) (each under
about 600 lines; copy the Device Mapping Editor's algorithms, never import `rig_*.js`). Spec: 16 S67-S76 (drawing; the
Claim gate's double-click runs `flowEditor.gate.open`), S78, S79, S81, S82, S96 (the drag is one step), S99 (drop
place), S102, S103, S104, S105, S107-S113 (drawing), S200, S202, S203 (Plain action drops). Tests: a QML test
(`test/qml/flow/tst_flow_canvas.qml`, new) that a drag ending outside a target makes no call, Esc cancels a drag, a
number shows only on a point with two connections, a single point of Merge Axis, Smart Toggle or Wait has no label,
and below 60% boxes draw as chips (fails today: no canvas).

**CONTROLBOX** (Sonnet; Q). New: `qml/FlowControlSettings.qml`. Changes: `qml/InputBehavior.qml`,
`qml/HatDirectionSelector.qml` (re-hosted, ids kept), `ui/profile_qml.rs` (`pub mod action_tree;` out),
`ui/profile_qml/bindings.rs` (keyed by a start's id; `BindingAt` keeps its fields and methods, 3.5),
`ui/profile_qml/buttons.rs` (it holds a `BindingAt`; only if a `BindingAt` method it calls changes),
`ui/profile_qml_model.rs` and `ui/profile_qml_model/bindings.rs` (off `action_tree_editors`), `ui/profile_qml/tests.rs`
(their parts) with its golden `test/golden_files/profile_qml_expected.json` (it pins `roots` and `signal:rootActionChanged`, `:1786-1902`). Deletes: the ui half of the tree editor,
`ui/action_tree_editors.rs` and `ui/action_tree_editors/tests.rs`, `ui/profile_qml/action_tree.rs` and
`ui/profile_qml/action_tree/` (their readers are switched in this wave: `app/editor_world.rs` FORMS-B;
`ui/action_editor_backend.rs`, `base_calls.rs`, `fields.rs` FORMS-A; CONTROLBOX's own files), merged in the batch
with FORMS-A and FORMS-B (section 9); the `ui/lib.rs` line is merge-only. Spec: 16 S85; 04 S69, S70, S108; 05 S43,
S46, S193. Tests: changing Treat as on a start with connections asks first and removes them on yes (fails: no start);
the Note writes `<note>`.

**API** (Opus; Q, and H for ctl). Changes: `app/shell/data_calls.rs` (the environment's `settings_have_edits`),
`app/shell/data_calls/{bindings_read,bindings_write,helpers,undo}.rs` and their tests, `app/binding_builder.rs`,
`app/plugin_host/apply.rs` (the Applier reads `settings_have_edits`, and writes the link as the start's `plugin-command` attribute, 3.1, as `app/binding_builder.rs` does: pending question 20 a)), `app/plugin_host/tests.rs`, `app/api_journal.rs`
(`follow_mode`/`forget_mode` reach the mode test; a step keeps the boxes it touched, 3.5),
`N/app/tests/control_api_guard.rs` (the two new calls), `tools/gremlin_mcp/server.py` (the bindings tools; new
`bindings_connect`, `bindings_disconnect`), `test/unit/test_gremlin_mcp.py`, the ctl crate's `bindings.move` help
(`N/ctl/src/cli.rs`, `help.rs`). Spec: 13 S10, S58 (4) (the refusal reads the drafts), S68 (the environment's fact),
S71, S72, S74, S83, S187, S188; 15 PLG-PANE-CHECK (Applier side); 16 S4 (API, Applier), S24 (refused the same).
Tests: `bindings.connect` refuses a loop with code `refused` and the sentence and makes no journal step;
`bindings.disconnect`, then Undo, then Redo keeps the box nothing reaches (fails: today the journal's `put_input`
releases it); `bindings.get` gives boxes and connections; `bindings.move` with `parent` is `bad_args`; the Applier's
add builds a start through the same builder. All fail today.

**APPREAD** (Sonnet; Q). Changes: `app/{hardware_world,trace_targets,monitor_tap,device_names,layout_pages,main_facts,
options_host,scripts,viewer_owners}.rs` and their tests, `app/test_mode/screens.rs` (`STATEFUL` becomes
`has_feedback_state`; the names from `shown_name`), and the test files with old-layout XML
`app/doctor_checks/profile/tests.rs`, `app/mapper_wiring/tests.rs`, `app/test_mode/main_run/tests/{e2e,gripes1}.rs`,
`app/test_mode/tests/{osc_and_options,seed_and_hooks}.rs`. It also changes `ui/device_map/labels.rs` (`has_actions`, `:117`, skips `tag == "root"` in the walks that `app/hardware_world.rs:189-206` sends: dead once no root entry is sent), `ui/device_map/labels/tests.rs` (`:79`) and `ui/device_map/testdata/{labels,chips}_golden.json`. Spec: 16 S4 (the rest of the carriers), S47 (names). Tests:
the test-mode screens send a state only for the kinds with `has_feedback_state` (fails: no registry; the same two
kinds as today); kept pin: the screens fixture runs a Tempo connected to a Smart Toggle (rewritten from its
`long-actions` fixture).

**FORMS-A** (Sonnet; Q). Changes: `ui/action_editors/base.rs` (+ tests: `append_action`, `drop_action`,
`remove_action` go), `ui/action_editors/simple.rs` with `ui/action_editors/simple/tests.rs` and `ui/action_editors/testdata/simple_golden.json` (the Chain form's `chainCount`, `addSequence` and `removeSequence` are its `chain_sequences` slots, `:407, :981-997, :1124`, which hold lists of child ids: they become the `steps` setting, 16 S23, fed by `fields.rs`' `chain_sequences`, `:395-410`; the `root` model at `:573` goes with the Root kind), `ui/action_editors/testdata/base_golden.json` (`:92, :164` pin `root`), `ui/action_editor_host.rs` (+ tests), `ui/action_editor_backend.rs` and
`ui/action_editor_backend/{base_calls,registry,fields,detached,play_sound}.rs` (records keyed by a box's `DraftId`,
3.5, with the box's point counts for the asking forms; Wait's `FIELDS` entry; names, forms and icons from the
registry; off `action_tree` and `KNOWN_TAGS`), `ui/action_editors.cpp` (the Reference `#include` and branch out),
`ui/action_editor_backend/{tests,rest_tests,unknown_tests}.rs` (`unknown_tests.rs:23` `include_str!`s `core/action_tree/testdata/expected.json`, which READERS deletes in wave 1: it takes its own copy of what it reads into `ui/action_editor_backend/testdata/`), `ui/action_editor_backend/macro_tag/tests.rs` and the
testdata (`detached.json`), and the rest of the backend folder, which follows the record's new shape (3.5: `item`
for `at`, the readers of `item_input`): `ui/action_editor_backend/{response_curve,map_to_xbox,map_to_keyboard,
map_to_logical_device,send_osc,rest_world,macro_tag,shared_vjoy_tests,vjoy_button_targets_tests}.rs`,
`ui/action_editor_backend/macro_tag/` and `ui/action_editor_backend/map_to_logical_device/tests.rs`, and every file of
`ui/action_editor_backend/testdata/` but `condition.json` (FORMS-B); `ui/options_window.rs`, `ui/options_window_model.rs`,
`ui/backends/options_window/layout.rs` (Add Action Menu from `offered_order`, Wait added, Reference gone). New:
`ui/action_kinds_model.rs`, `ui/action_editors/offered.rs` (3.10a). Deletes: `ui/action_editor_backend/reference.rs`,
`ui/action_editor_models/reference_model.rs`, `ui/action_editor_reference_model_bridge.rs`,
`ui/action_editors/reference.rs` and `ui/action_editors/reference/tests.rs`, their testdata. Merged first in wave 2,
in one batch with FORMS-B and CONTROLBOX. Spec: 16 S47 (ui lists), S51, S127, S128 (record per box), S131, S135 (the
person's order and hiding); 05 S3, S4, S6, S8, S135; 01 S53. Tests: opening a box's editor by its draft gives the
form's path from the registry; the Add Action Menu lists Wait under Logic and Timing and no Reference (fails: hand
lists today); `offered_kinds` keeps the person's order and hides a hidden kind (fails: no such function).

**FORMS-B** (Sonnet; Q). Changes: the bridges `ui/action_editor_{condition_model,effect_editors,group_b,macro_editor,
map_editors,response_curve,simple_editors}_bridge.rs` (`get_actions`, `append_action`, `drop_action`,
`remove_action` out of every declaration), `ui/action_editor_models.rs` (the Unknown action's bridge: the same four
declarations and `root_action_id` out; `pub mod reference_model;` out), `ui/action_editor_models/{group_b,qt_support,
macro_editor}.rs`, `ui/action_editor_backend/{axis_pair,condition,merge_axis}.rs`,
`ui/action_editor_backend/condition/tests.rs` and `ui/action_editor_backend/testdata/condition.json` (pick lists out;
the mode test's rows), the Condition editor's engine, which gains the mode-test kind (16 S41, S45): `ui/action_editors/condition.rs` (`Kind`, `:216-222`) with `ui/action_editors/condition/tests.rs` and `ui/action_editors/testdata/condition_golden.json`, and `ui/action_editor_models/condition_model.rs` (`kind_index`, `:67-74`, an exhaustive match that the new kind breaks), the forms' pick-list rule `ui/action_editors/axis_pair.rs` (`:100-131` emits
`library.used_elsewhere`, `library.adopt`, `binding.append_action`, `binding.remove_action` and
`binding.rootActionChanged`, which 16 S16 removes) with `ui/action_editors/axis_pair/tests.rs` and
`ui/action_editors/testdata/axis_pair_golden.json`, `app/editor_world.rs` (`actions_for` from `offered_for`; off
`action_tree_editors`; `EditorUi` loses `binding_redrawn` and `editor_objects`, 3.5), and the app's editor worlds with
their tests, `app/editor_worlds.rs` and every file under `app/editor_worlds/` (`curve_world.rs` and `picker.rs` read
`item_input` and `Record.item`, 3.5; `curve_world/tests.rs:60` `add_binding(&key)` becomes `add_start`;
`lists/tests.rs` and `curve_world/tests.rs` build the new `Record`; the `EditorUi` stand-in in `tests.rs`), and
`app/editor_install/tests.rs` (its `EditorUi` stand-in). Spec: 16 S16, S45, S129, S130; 05 S120, S191, S192, S195
(backend). Tests: a Merge Axis editor has no pick list call (fails: `pick_list` today); a new mode test starts on the
mode given by the editor (16 S45); the Response Curve editor of a box draft follows the axis of the first start that
reaches the box (`curve_world`, fails: no box drafts).

**FORMS-QML** (Sonnet; P). Changes: `action_plugins/{condition,tempo,double_tap,split_axis,axis_delta,
dual_axis_deadzone,merge_axis,chain,smart_toggle,hat_buttons}/*Action.qml` (no child lists, drop areas or
`ActionSelector`; Merge Axis and Dual Axis Deadzone keep only First axis and Second axis; the Condition's mode test
row; Steps and 4-way / 8-way ask first when a point with connections would go), `qml/action_kinds.js` (3.10: the kinds
from the registry, and `_types` keyed by kind and window), `qml/OptionActionSequenceOrdering.qml`, and `action_plugins/macro/MacroAction.qml` (only the comment at `:991` that names `InputConfiguration.qml`, which REMOVE deletes). Deletes:
`action_plugins/reference/`. Spec: 16 S23, S45, S46 (label data), S52, S128, S129, S130, S131; 05 S49, S191, S192,
S195; 13 S167. Tests: `test/unit/test_forms_have_no_lists.py` (new: no `ActionNode`, `ActionDragDropArea` or
`ActionSelector` in `action_plugins/`; fails today), a QML test with the Response Curve form open in two windows, each
declaring under its own window (fails: the cache is keyed by kind), and the action guard.

**SHELL** (Sonnet; P, and Q for the three Rust files). Changes: `qml/MainToolbar.qml`, `qml/MainMenuBar.qml`,
`qml/main_commands.js` (also `actionList()` answers `not_ready` for the closed update window, with 13 S161's words),
`qml/MainWindows.qml` (`openBindingFlowEditor`), `qml/Main.qml` (the pane forwarders go; Search's and Health's "go to
binding" open the editor; the lines CONVWIN gives: `MainConvert {}` and no Forget It for an old-layout last profile),
`qml/MainPanes.qml`, `qml/MainRun.qml`, `qml/MainDialogs.qml`, `qml/helpers.js` (`closeActionPanes` goes),
`qml/open_ids.js`, `qml/help_links.js`, `qml/DialogAutoMappingTool.qml`, `qml/DialogDevicePack.qml`,
`qml/DialogHistory.qml`, `qml/SensitivityWindow.qml` (their pane calls), `app/shell/window_calls.rs`,
`ui/main_window/backend/open_ids/tests.rs`, `ui/window_plumbing/tools/window_calls/tests.rs` (`:58, 148, 153, 211` pin `editor.bindingAction`, `bindings.action.open` and `editor.pane.close`, which go). Spec: 16 S54 (one window), S139, S140, S141, S142, S143 (stage 1 item),
S144, S147, S148 (the open call); 01 S58, S65, S67, S68, S167, S255, S256, S257, S259, S260; 13 S161 (the update
window's `not_ready`), S162. Tests: `test/unit/test_flow_editor_ways_in.py` (new: the toolbar button after Mapping
Editor with its caption, tooltip and id; Tools › Mapping order; palette words flow, connection, library; fails
today). `test_open_ids.py` is PINS's: SHELL sends PINS the new open id.

**ROWS-QML** (Sonnet; P). Changes: `qml/ControlTree.qml` (no child rows or caret; the path lines; double-click and
Enter), `qml/control_menu.js` (S132's order; Edit in Flow Editor and Insert), the four pages
`qml/{DeviceBindingsPage,KeyboardPage,LogicalPage,OscPage}.qml` (no ActionPane; Ctrl+E beside Undo and Redo, enabled
while the profile is running). New: `qml/BindingPathLine.qml`, `qml/BindingHoverPicture.qml` (from the row's `hover`
role, 3.9), `qml/control_menu_insert.js`, `qml/ControlTreeKeys.qml` (if the handlers would push `ControlTree.qml` past
about 1,300). Spec: 16 S115, S116-S126 (drawing), S132, S133, S134 (menu), S136, S137, S138, S147, S149; 05 S12, S16,
S17, S20, S74, S121, S126, S131, S135, S142; 09 S10, S12, S129, S130, S135, S197; 01 S67. Tests: a row click selects
only. The menu's expected order (`test/unit/control_menu_expected.json` and its harness) is PINS's: ROWS-QML sends
PINS S132's order with no Add Action.

**ROWS-RUST** (Opus; Q). Changes: `ui/binding_pages.rs` (its `forward_profile!` macro, `:153-283`, forwards the page
trait's calls to PAGEBACK's layout profile backend; each forwarded call the trait drops or changes,
`control_layout/traits.rs:39, 41, 66, 74, 86, 246`, follows it: `undo_waits(pane_open)`, `sequences`, `leaves`,
`remove_binding(real, index)`, `draft_open`, `draft_reopen`, `draft_state`, `draft_commit`, `draft_discard`),
`ui/binding_pages/control_layout.rs` (`mod pane;` out, `mod flow_calls;` and `mod read_calls;` in),
`ui/binding_pages/control_layout/{rows,rows_build,traits,edit,state,undo,events,filter}.rs` and their tests,
`ui/binding_pages/testkit.rs`, `ui/binding_pages/random_walk.rs`; `ui/binding_pages/{hardware_layout,keyboard_layout,
logical_layout,qt_base,keyboard_qt}.rs` and `ui/binding_pages/osc_layout/*` with their tests and goldens;
`ui/binding_catalog.rs` (`EditLock`). New: `ui/binding_pages/control_layout/flow_calls.rs` (the row calls of 3.16,
so `hardware_layout.rs`, 1155 lines, gains nothing). Deletes: `ui/binding_pages/control_layout/pane.rs`, apart from the methods in it that are not the pane's (`:224-294`): ROWS-RUST keeps `can_undo`, `can_redo`, `last_change`, `undone`, `undo_tip`, `redo_tip`, `selection_label`, `key_at` and `groups`, moved with the same signatures into a new `ui/binding_pages/control_layout/read_calls.rs` (so PAGEBACK's `osc_layout` tests and the pages keep calling them); `parent_count`, `parent_titles` and `top_label` go with the pane unless something else reads them. Each page
registers its `set_page_restore` (3.5) and pushes its layout steps with `push_page_step` (OSC feedback with
`passes_lock`). Spec: 16 S88, S89, S90, S91 (pages on the one list), S120 (rows follow every change), S121 (the
`hover` role), S123, S124, S125, S134 (`insert_item`), S135 (the row Insert's order), S137, S149; 05 S35, S36, S37,
S48, S121, S127; 06 S83; 09 S26, S27, S131, S156; 15 PLG-PANE-CHECK (the pages no longer install a pane check:
`qt_base.rs:350` `any_pane_has_edits` and its tests go with the pane; the fact is now the model's
`box_drafts_have_edits`).
Tests: a page rename and an editor connection undo in time order from either window (fails: per-page lists);
`insert_item` adds one step "Insert <action>" and makes the binding when there is none; the row's `paths` role follows
an Undo.

**ROWS-BRIDGE** (Sonnet; Q). The pages' Qt bridges, which ROWS-RUST's calls reach QML through. Changes:
`ui/control_layout_model.rs` (`begin_pane`, `pane_dirty`, `commit_pane`, `discard_pane`, `pane_model`,
`pane_model_changed`, `pane_lost` and the `install_pane_check` call at `:401` out; the three invokables and the two
roles of 3.16 in), `ui/hardware_layout_model.rs`, `ui/keyboard_layout_model.rs`, `ui/logical_layout_model.rs`,
`ui/osc_layout_model.rs` (and `ui/keyboard_layout_model.cpp`, `ui/logical_layout_model.cpp` if they name the pane),
`ui/layout_pages.rs` (`make_pane_model`, `drop_pane_model` out), `ui/plugins_port.rs` (`PaneCheck`,
`install_pane_check`, `pane_has_changes` out: the check reads the model, 3.12). Spec: 16 S149 (the invokables reach
QML); 15 PLG-PANE-CHECK (the old check goes). Tests: a source check that no bridge declares a pane call and each bridge
that declared one declares `edit_in_flow`, `insert_kinds` and `insert_item` (fails today: the pane calls are there).

**PAGEBACK** (Sonnet; Q). Changes: `ui/backends/hardware_layout.rs`, `ui/backends/hardware_layout/{notes,tests}.rs`,
`ui/backends/layout_profile.rs` (+ tests, testdata: the pane draft calls go), `ui/backends/sensitivity.rs`,
`ui/backends/sensitivity/{read,write}.rs` (+ tests; its `pane_dirty` becomes "a settings dialog has edits"),
`ui/sensitivity_world.rs`, `ui/sensitivity_world/{side,window,tests}.rs` (the `pane_dirty` they implement),
`ui/sensitivity_world/qt.rs` (an `EditorWorld`: `binding_redrawn` and `editor_objects` out, 3.5),
`ui/sensitivity_window/texts.rs` (`kept_write_problem`'s `pane_open` callback and its `PANE_OPEN` text, `:66-84`,
05 S156: the caller's fact is now "a settings dialog has edits"; the constant's name `PANE_OPEN` stays, so its other readers `ui/sensitivity_window/properties.rs` (`:231, 248`) need no change, and PAGEBACK changes the expected sentence in `ui/sensitivity_window/tests.rs:720`),
`ui/backends/logical_layout/links.rs`, `ui/backends/keyboard_layout*`, the four test files that build the pages' models: `ui/backends/layout_profile/test_world.rs` (`PaneModels`, `RustLayoutProfile::new(…, panes, …)`, `:298-308`), `ui/backends/osc_layout/tests.rs`, `ui/backends/osc_layout/tests/races.rs` (`ControlLayout::new`, `key_at` `:86, :191`, `undo` `:104, :193`) and `ui/backends/osc_layout/tests/walk.rs`, and the test files with old-layout XML
`ui/backends/device_map_pairing/card_tests.rs`, `ui/backends/xbox_page/count_tests.rs`,
`ui/control_picker_model/tests.rs`, `ui/backends/logical_layout/tests.rs` (section 4.5). PAGEBACK is merged in batch
10 with ROWS-RUST, whose page forwarder (`binding_pages.rs`) forwards to `layout_profile.rs`; between FORMS-A's trait change (batch
8) and batch 10, `ui/sensitivity_world/qt.rs` is an expected error (section 9).
Spec: 16 S4 (Sensitivity, Logical Device links); 05 S156, S157. Tests: the
Sensitivity window's Save writes a Condition with its true and false connections and reads them back (fails: it
writes lists).

**CONVWIN** (Sonnet; Q). New: `qml/ConvertFilesWindow.qml`, `qml/MainConvert.qml`, `ui/convert_window.rs` (+ tests),
`ui/convert_window_model.rs`, `app/converter_host.rs`, `app/recycle_bin.rs` (the one Recycle Bin owner: today's two
copies in `app/log_files_host.rs:85-95` and `app/plugin_host/program.rs:111` call it; CONVWIN changes those lines),
`app/shell/start_steps/convert_tests.rs`. Changes: `app/shell/start_steps.rs` (also `plugin_names()` at `:569`
becomes `offered_order()`), `app/shell/start_steps/tests.rs` (`PLUGINS.len()` at `:733`, `:763` from the registry),
`app/shell/program/install.rs`, `app/shell/program/start_window.rs`, `ui/window_plumbing/tray.rs`, `app/tray_host.rs`,
`ui/main_window/backend/profile_files.rs`, `app/shell/data_calls/profile.rs` (the old-layout answer, the
`profile.state` key `settings_open` at `:45`, 3.12, and at `:284` a failed import's clean-up, `model.release(&added)`,
which removes the boxes it added with `delete_boxes` since `release` goes in wave 1, 3.5), `app/shell/start_steps/show_tests.rs` (the start order pin). Spec: 16
S277, S278, S280-S285, S288, S293 (open), S294, S295, S298, S299, S300, S301, S303, S304, S305; 01 S9, S263, S264,
S265, S266, S267, S268; 04 S22, S106, S107; 10 S85, S86; 13 S68 (the key), S161 (`convert`), S184, S185, S186. Tests:
a test home with an old profile shows the window before the last profile opens (fails: no gate); Not Now starts with a
new empty profile and no Forget It; a tray start waits and sets the tooltip; `profile.load` of an old file answers
`failed` with the sentence; Delete sends only the Old layout folder to the fake Recycle Bin.

**OSC** (Sonnet; Q). Changes: `app/osc_feedback.rs` (+ tests), `ui/osc_feedback_window.rs`,
`qml/OscFeedbackEditor.qml`. The row forms in `core/osc_files.rs` are PACK's (wave 1); OSC shows and edits them as
question 11 a) says. Spec: 16 S311, S312, S313 (reader side); 09 S157, S158, S198. Tests: a row with `actions` of two
ids is on when either is on (fails: one id today); the editor shows such a row as its first copy's box with
"(+n copies)", and choosing another action replaces the list with one id.

**E2E**, **CARRY** and **PINS** start with wave 2 (section 6).

### Wave 3, removal, fixtures, guards, map

**REMOVE** (Haiku; Q for the window placement pair, P for the rest). Deletes: `qml/{ActionPane,ActionNode,
RootActionNode,ActionDragDropArea,InputItemBinding,InputItemBindingConfigurationHeader,InputConfiguration,
ActionSelector,TriggerMode}.qml` (`TriggerMode.qml` is used only by `ActionNode.qml:315` and declares `editor.node.set.activateOnPress` and `.activateOnRelease`, two of the 36 ids that go; question 3's rows in the box dialog replace it) and any file of the Reference action left. Changes: `ui/window_placement.rs`
(`action_pane_width`, `set_action_pane_width`, `:539-545`) and `ui/window_placement_model.rs` (`:114`, `:117`,
`:434-440`): read only by `qml/ActionPane.qml:300`, so they go with it; `test/unit/test_scroll_bars_and_growing_text_qml.py`
(from PINS: the `_KNOWN_UNFIXED` entries of the files it deletes, `ActionPane.qml` and `ActionSelector.qml`, out, or
the ratchet fails on a stale count, `:329-336`). The Rust halves of the tree editor went in
waves 1 and 2 (READERS, CONTROLBOX). Spec: 16 S124, S131, S150 (the controls whose ids go); 05 S17. Tests:
`test/unit/test_row_lookup.py` (`ActionNode.qml` out of NOT_MOVED_YET), and a guard that no QML or Rust file names a
deleted file (in GUARDS). Before deleting, it greps the repository's named folders for each file's name and stops on
any reader left.

**FIXTURES** (Haiku; P, after the lead's run). The lead runs the converter's tool test once over the repository's
test data (section 6); FIXTURES fixes what it reports: the expected JSON and golden texts that pin today's shapes, the
text fixtures it could not convert (each named, with the reason), and `test/behaviour/osc_support.py` and the
`test/parity_ui` builders that write the old layout (`test/parity_ui/{pack_helpers,test_share_devices,
test_vjoy_viewer_complaint,test_vjoy_viewer_modes}.py`, section 4.5). Not the files PINS owns (section 6). Spec: 16 S290 (the test
data converted by the converter).

**GUARDS** (Sonnet; P, Q for the Rust guard). New: `test/unit/test_flow_names.py` (no type named bare `Connection` in
the new code; no "Flow window"; no "tick"). Changes: `N/actions/tests/registry.rs` (from REG: the registry guard
extended to every list left in 3.4), `test/unit/test_list_pages_alike.py` (no ActionPane),
`test/unit/test_program_map_covers_files.py` only if a new folder rule is needed, `ui/gripes_gg4_x1_tests.rs`,
`ui/gui_gripes_gg4b_tests.rs`, `ui/export_import_fix_tests.rs` (they read the pane). Spec: 16 S47 (the guard),
RB1-RB8 (section 7 of page 16); 13 S120, S127 (with the lead's id list). Tests: each guard fails on a planted case (an
undeclared kind; a pane on a page; a bare `Connection`).

**MAP** (Sonnet; P). Owns `claude/program-map/*.md` (sections 2, 3, 4, 5, 10, 11, the statement test tags and the
"(not built yet: BINDING-FLOW stage 1)" tags turned to "(built 2026-12-…, BINDING-FLOW stage 1)" only for what the
build shows working), `claude/program-map/README.md` counts, `claude/plans/README.md` and `claude/audits/README.md`
lines. It applies every group's map lines from their reports. Spec text changes the user approves in section 12 are
the lead's, before wave 0. Spec: CLAUDE.md change control 6; 16 sections 2, 10, 11. Tests:
`test_program_map_covers_files.py`, `test_spec_line.py`, `test_checkbox_words.py` pass on the merged tree.

### 4.5 Test files with old-layout XML whose program file no group changes

Found by the reviews (`tests_owned.py`, `git grep root_action`) and by the scan of the lead's fixture list, re-run by
CONTRACT-FIX2 (`git grep` over `native/crates`, `test`, `tools` and `action_plugins` for `<root-action`,
`<action-configuration`, `<action-id>`, `root_action`, the old list tags such as `true-actions` and `chain-0`, and a
profile root of version 14, 15 or 16, quoted plain or `\"`-escaped). Each owner rewrites the file's old-layout XML in
its own wave, so none is found only at the end. A core or actions file must be rewritten in wave 1, since core's and
the actions crate's tests run at checkpoint B:

| File | Owner (wave) |
|---|---|
| `N/actions/tests/auto_mapping_golden.rs` | READERS (1) |
| `N/actions/tests/plugin_link.rs`, `actions/macro_action/tests.rs`, `N/actions/tests/save_drafts.rs` (`:67`, a Condition with `<true-actions/><false-actions/>`) | LEAVES (1) |
| `core/imported_setup/tests.rs`, `app/imported_setups/tests.rs`, `app/library_wiring/tests.rs` | LIBRARY (1) |
| `core/device_pack/export/tests/export_fixes.rs`, `app/pack_owners/xi_fix_x4_tests.rs` | PACK (1) |
| the tests of `device_pack.rs`: `core/device_pack/tests/{mod,import_core_fixes,imported_action_refs,library_port_import_undo,refusals,same_file,share_in,undo}.rs` (`imported_action_refs.rs:635` reads `b.root_action`, so core does not compile at checkpoint B without it; `same_file.rs:192-198` pins "only versions 14 and 15 and 16"); the tests of `device_zip.rs`: `core/device_zip/tests.rs`, `core/device_zip/xi_fix_x3_tests.rs` | PACK (1) |
| `app/shell/diff_calls/tests.rs`, `core/history/tests.rs` (the tests of `history.rs`) | HISTORY (1) |
| `core/search_index/tests.rs` (the tests of `search_index.rs`) | READERS (1) |
| `app/doctor_checks/profile/tests.rs`, `app/mapper_wiring/tests.rs`, `app/test_mode/main_run/tests/{e2e,gripes1}.rs`, `app/test_mode/tests/{osc_and_options,seed_and_hooks}.rs`, `app/test_mode/tests/runtime_and_pump.rs` (version 16 profiles, `:651`, `:921`, `:960`, `:1223`), `app/runtime/tests.rs` (`:1174`, a version 14 profile) | APPREAD (2) |
| `app/plugin_host/tests.rs` | API (2) |
| `ui/action_editor_backend/condition/tests.rs` | FORMS-B (2) |
| `ui/action_editor_backend/macro_tag/tests.rs`, `ui/action_editor_backend/testdata/detached.json` | FORMS-A (2) |
| `ui/backends/device_map_pairing/card_tests.rs`, `ui/backends/xbox_page/count_tests.rs`, `ui/control_picker_model/tests.rs`, `ui/backends/logical_layout/tests.rs` (`:629`, a version 16 profile) | PAGEBACK (2) |
| `test/behaviour/test_description_reference.py`, `test/behaviour/profiles/amore_description_reference.xml` (the Reference action's behaviour test: deleted, 16 S15) | PINS (2) |
| `test/parity_ui/{pack_helpers,test_share_devices,test_vjoy_viewer_complaint,test_vjoy_viewer_modes}.py` (Python builders that write the old layout) | FIXTURES (3) |

### 4.5a Every Rust and Python file with old-layout XML, by the group that rewrites it

The same scan, every file with its owner by the blocks above, the tests rule (section 1's "Ownership of tests") and
the table of 4.5: 179 files (174 Rust, 5 Python), all owned. A file passed between waves is listed under its later
owner, which rewrites its XML (the kind files under REG's `declaration()`, section 2). The lead copies each group's
row into its brief. The 167 text files with the old layout (130 `.xml`, 35 `.json`, one `.txt`, one `.md`) are the
fixture conversion's (section 6);
the 9 packs go through `convert_pack`.

| Owner (wave) | Files | Files with old-layout XML or `root_action` |
|---|---|---|
| FORMAT (0) | 4 | `core/profile_xml/mod.rs`, `core/profile_xml/read.rs`, `core/profile_xml/tests.rs`, `core/profile_xml/write.rs` |
| TESTKIT (0) | 2 | `actions/props.rs`, `actions/testkit.rs` |
| COND (1) | 3 | `actions/condition.rs`, `actions/condition/tests.rs`, `actions/gmap_write/condition.rs` |
| DRAFT (1) | 3 | `core/profile_model/library_ops.rs`, `core/profile_model/snapshots.rs`, `core/profile_model/tests_ops.rs` |
| EDIT (1) | 3 | `core/profile_model/actions.rs`, `core/profile_model/inputs.rs`, `core/profile_model/library.rs` |
| ENGINE (1) | 4 | `core/wiring/callbacks.rs`, `core/wiring/runtime.rs`, `core/wiring/tests.rs`, `core/wiring/tests/build.rs` |
| HEALTH (1) | 3 | `app/search_health/tests.rs`, `core/health.rs`, `core/health/tests.rs` |
| HISTORY (1) | 7 | `app/profile_host/tests.rs`, `app/shell/diff_calls/tests.rs`, `core/history/describe_text.rs`, `core/history/tests.rs`, `core/history_profile/tests.rs`, `core/profile_diff.rs`, `core/profile_diff/tests.rs` |
| LEAVES (1) | 15 | `N/actions/tests/plugin_link.rs`, `N/actions/tests/save_drafts.rs`, `actions/action_feedback/tests.rs`, `actions/change_mode.rs`, `actions/macro_action/tests.rs`, `actions/map_to_keyboard.rs`, `actions/map_to_vjoy/tests.rs`, `actions/pause_resume.rs`, `actions/play_sound.rs`, `actions/run_command.rs`, `actions/send_osc.rs`, `actions/text_to_speech.rs`, `actions/unplug_tests.rs`, `actions/validity.rs`, `actions/validity/tests.rs` |
| LIBRARY (1) | 7 | `app/imported_setups/tests.rs`, `app/library_store/tests.rs`, `app/library_wiring/tests.rs`, `core/imported_setup/tests.rs`, `core/library_contents/canon.rs`, `core/library_copy/helpers.rs`, `core/library_profiles.rs` |
| LOAD (1) | 3 | `core/profile_model/load.rs`, `core/profile_model/mod.rs`, `core/profile_model/tests.rs` |
| PACK (1) | 15 | `app/pack_owners/xi_fix_x4_tests.rs`, `core/device_pack/export/tests/export_fixes.rs`, `core/device_pack/plan.rs`, `core/device_pack/tests/import_core_fixes.rs`, `core/device_pack/tests/imported_action_refs.rs`, `core/device_pack/tests/library_port_import_undo.rs`, `core/device_pack/tests/mod.rs`, `core/device_pack/tests/refusals.rs`, `core/device_pack/tests/same_file.rs`, `core/device_pack/tests/share_in.rs`, `core/device_pack/tests/undo.rs`, `core/device_zip/actions.rs`, `core/device_zip/collect.rs`, `core/device_zip/tests.rs`, `core/device_zip/xi_fix_x3_tests.rs` |
| READERS (1) | 18 | `N/actions/tests/auto_mapping_golden.rs`, `core/action_analysis/tests.rs`, `core/action_tree.rs`, `core/action_tree/tests.rs`, `core/action_write.rs`, `core/auto_mapping.rs`, `core/binding_edit.rs`, `core/binding_edit/tests.rs`, `core/bound_unclaimed.rs`, `core/device_sounds.rs`, `core/doctor_profile.rs`, `core/doctor_profile/tests.rs`, `core/rules.rs`, `core/rules/tests.rs`, `core/search_index/profile_rows.rs`, `core/search_index/tests.rs`, `core/usages.rs`, `core/usages/tests.rs` |
| RECORD (1) | 2 | `core/wiring/path_record.rs`, `core/wiring/path_record/tests.rs` |
| SHAPES (1) | 12 | `actions/axis_common.rs`, `actions/axis_delta.rs`, `actions/chain.rs`, `actions/dual_axis_deadzone.rs`, `actions/gmap_write/axis_delta.rs`, `actions/gmap_write/chain.rs`, `actions/gmap_write/dual_axis_deadzone.rs`, `actions/gmap_write/hat_buttons.rs`, `actions/gmap_write/split_axis.rs`, `actions/merge_axis.rs`, `actions/response_curve.rs`, `actions/split_axis.rs` |
| SUMMARY (1) | 5 | `core/binding_summary.rs`, `core/binding_summary/tests.rs`, `core/library_contents.rs`, `core/library_contents/speed_tests.rs`, `core/library_contents/tests.rs` |
| TIMED (1) | 5 | `actions/double_tap.rs`, `actions/gmap_write/double_tap.rs`, `actions/gmap_write/tempo.rs`, `actions/tempo.rs`, `actions/tempo/test_util.rs` |
| API (2) | 5 | `app/binding_builder.rs`, `app/plugin_host/apply.rs`, `app/plugin_host/tests.rs`, `app/shell/data_calls/bindings_read.rs`, `app/shell/data_calls/helpers.rs` |
| APPREAD (2) | 16 | `app/doctor_checks/profile/tests.rs`, `app/hardware_world.rs`, `app/layout_pages.rs`, `app/mapper_wiring/tests.rs`, `app/runtime/tests.rs`, `app/scripts.rs`, `app/test_mode/main_run/tests/e2e.rs`, `app/test_mode/main_run/tests/gripes1.rs`, `app/test_mode/screens.rs`, `app/test_mode/tests/osc_and_options.rs`, `app/test_mode/tests/runtime_and_pump.rs`, `app/test_mode/tests/seed_and_hooks.rs`, `app/trace_targets.rs`, `app/trace_targets/parity_tests.rs`, `app/viewer_owners.rs`, `app/viewer_owners/tests.rs` |
| CONTROLBOX (2) | 6 | `ui/action_tree_editors/tests.rs`, `ui/profile_qml/action_tree/tests.rs`, `ui/profile_qml/bindings.rs`, `ui/profile_qml/tests.rs`, `ui/profile_qml_model.rs`, `ui/profile_qml_model/bindings.rs` |
| FORMS-A (2) | 10 | `ui/action_editor_backend/base_calls.rs`, `ui/action_editor_backend/detached.rs`, `ui/action_editor_backend/macro_tag/tests.rs`, `ui/action_editor_backend/play_sound.rs`, `ui/action_editor_backend/reference.rs`, `ui/action_editor_backend/tests.rs`, `ui/action_editor_backend/unknown_tests.rs`, `ui/action_editor_host.rs`, `ui/action_editor_host/tests.rs`, `ui/action_editor_reference_model_bridge.rs` |
| FORMS-B (2) | 13 | `ui/action_editor_backend/axis_pair.rs`, `ui/action_editor_backend/condition.rs`, `ui/action_editor_backend/condition/tests.rs`, `ui/action_editor_condition_model_bridge.rs`, `ui/action_editor_effect_editors_bridge.rs`, `ui/action_editor_group_b_bridge.rs`, `ui/action_editor_macro_editor_bridge.rs`, `ui/action_editor_map_editors_bridge.rs`, `ui/action_editor_models.rs`, `ui/action_editor_models/group_b.rs`, `ui/action_editor_models/qt_support.rs`, `ui/action_editor_response_curve_bridge.rs`, `ui/action_editor_simple_editors_bridge.rs` |
| PAGEBACK (2) | 11 | `ui/backends/device_map_pairing/card_tests.rs`, `ui/backends/hardware_layout.rs`, `ui/backends/layout_profile.rs`, `ui/backends/layout_profile/tests/scan_count.rs`, `ui/backends/logical_layout/links.rs`, `ui/backends/logical_layout/tests.rs`, `ui/backends/sensitivity/read.rs`, `ui/backends/sensitivity/tests.rs`, `ui/backends/sensitivity/write.rs`, `ui/backends/xbox_page/count_tests.rs`, `ui/control_picker_model/tests.rs` |
| ROWS-RUST (2) | 2 | `ui/binding_pages/control_layout/traits.rs`, `ui/binding_pages/hardware_layout.rs` |
| FIXTURES (3) | 5 | `test/behaviour/osc_support.py`, `test/parity_ui/pack_helpers.py`, `test/parity_ui/test_share_devices.py`, `test/parity_ui/test_vjoy_viewer_complaint.py`, `test/parity_ui/test_vjoy_viewer_modes.py` |

## 5. What needs cargo, and where

No writer runs cargo. The lead and the batch builder do, in these places:

| Where | What | Groups it covers |
|---|---|---|
| Helper box (Linux, `\\aibox\z`, cargo-xwin 0.25 with clang-cl, about 90 s per archive) | `cargo check`, clippy and fmt of the non-Qt crates (core, actions, os_win, drivers, helper, ctl, the plugins) for x86_64-pc-windows-msvc, and core's tests under Wine | wave 0 (checkpoint A); wave 1 (checkpoint B: the core and actions crates complete); the core parts of RECORD, HEALTH, HISTORY, LIBRARY; the ctl part of API. The box also reviews diffs read-only (section 9) |
| `E:\RustBuild\j3` (PC, no Qt needed) at checkpoint B | the fixture conversion run and the actions crate's tests (section 9) | wave 1 |
| `E:\RustBuild\j3b` (PC, Qt) | the compile check after each wave 2 merge batch: `cargo clippy` of ui and app | every Q group |
| `E:\RustBuild\j3` (PC, Qt, warm) | the one build at the end, the full crate suites, `deploy_batch.py` into the batch's own folder | all |
| `E:\RustBuild\split-rust1`, `split-rust2` (PC, Qt) | fixers that need a Qt build after a merge breaks, at most two at once | a fixer of any Q group |
| none | QML, JS, Python and docs | HELP, EDFRAME, EDCANVAS, FORMS-QML, SHELL (QML part), ROWS-QML, PINS, E2E, FIXTURES, MAP; Python guards run with the Poetry Python |

At most four heavy builds at once on the PC (the PC froze at six). The helper box may also run qmllint over the QML
groups' branches as a read-only job.

## 6. Test-only groups

**E2E** (Sonnet; starts with wave 2; runs at the end). New: `test/behaviour/test_binding_flow.py`. On a real test copy
through the control API, from the spec's declared actions only: `window.open {id: tools.bindingFlowEditor, args}`;
`flowEditor.box.add` and `flowEditor.connection.add` build a Tempo with two boxes; a loop without Wait is refused with
the sentence; Undo and Redo; with the profile running, `flowEditor.box.move` works and `flowEditor.connection.add`
answers "The profile is running."; `bindings.row.editInFlow` opens at the row; `bindings.row.insertItem` adds a box;
`bindings.connect` and `bindings.disconnect`; a test home with an old-layout profile shows the update window, answered
with `convert.*` (13 S186), and the profile then opens with the same controls, actions and outputs. Fails today: none
of these ids or calls exist.

**CARRY** (Sonnet; starts with wave 2). The proof that boxes, connections and places travel through every path that
carries a binding: Library (Save Configuration, Restore, Copy to Another Stick), Export and Import (profile and
device), History (an entry's Before and After, Restore of a whole profile and of one input, a places-only save makes no
entry), Device Pack (export, import with new ids and places kept, Undo Import), the control API (`bindings.get`,
`profile.diff`) and the MCP tools (`gremlin_bindings_get`, `gremlin_bindings_move`, `gremlin_profile_save`). New test
files only, beside the owners' tests: `core/device_pack/tests/connections.rs`, `core/library_copy/tests/connections.rs`,
`core/history_profile/tests/places.rs`, `app/shell/data_calls/tests_connections.rs`,
`test/unit/test_gremlin_mcp_connections.py`; the `mod` lines are merge-only. Each test builds one profile with a fork,
a join, a Wait loop, a shared box and placed boxes, sends it through the path and compares boxes, connections (with
their order) and places. Fails today: there are no connections to carry.

**PINS** (Sonnet; starts with wave 2). Updates the Python tests and harness files that pin the old layout or the
pane, and is the one owner of each in wave 2: `test/unit/control_menu_harness.qml`, `control_menu_pages.js`,
`control_menu_expected.json` (S132's order, from ROWS-QML's report), `test_control_menu.py`, `test_open_ids.py` (the
new open id, from SHELL's report), `test_help_show_links.py`, `test/unit/qml/SidePanelHarness.qml` (if question 5 is
a)), `test/parity_ui/test_every_window_opens.py` (adds `tools.bindingFlowEditor`), `test/parity_ui/test_actions_219_more.py` (`:135, 166` pin `bindings.action.open` and `editor.pane.close`, which go),
`test/unit/test_scroll_bars_and_growing_text_qml.py` (the `_KNOWN_UNFIXED` ratchet, `:216-260`: the counts of the
QML files wave 2 changes, from the QML groups' reports; today it lists ConditionAction, DualAxisDeadzoneAction,
OptionActionSequenceOrdering, ControlTree, DeviceBindingsPage and LogicalPage among them; and the new QML under its
growth check; the file passes to REMOVE in wave 3), `test/qml/**` tests that drive
ActionPane or ActionNode, the Reference behaviour test (`test/behaviour/test_description_reference.py` and
`test/behaviour/profiles/amore_description_reference.xml`, deleted: 16 S15) and the `test/behaviour/profiles`
fixtures that the converter can't reach (named in the conversion run's report; FIXTURES takes every other file the run
reports). It changes only expectations that the spec changes, and lists each with its statement.

**The fixture conversion** (lead, at checkpoint B, once the core and actions crates compile):
`cargo test -p gremlin_core --test convert_fixtures -- --ignored`, run from the lead's `bf/stage1` checkout with
`CARGO_TARGET_DIR=E:\RustBuild\j3`, converts in place every text fixture in these folders: `native/crates/*/src/**/testdata/`, `test/behaviour/profiles/`, `test/golden_files/` and `test/unit/xml/` (167 text files by the scan of 4.5; the 9 tracked `.gmap` and `.zip` packs through `convert_pack`). The 130 `.xml` files and the one `.txt` file that is a whole profile are converted as profiles. Of the 35 `.json` files the tool converts each string value that holds old-layout profile or pack XML (by `is_old_layout`) and leaves every other value; a file whose old shape is in its keys or its expected output is listed in the report for FIXTURES. The one Markdown file, `test/behaviour/README.md`, is not converted: it is listed in the report for FIXTURES (the contract's reading). The run keeps the old-shape copies only under
`core/converter/testdata/`, and prints what it could not convert. The lead reads the diff and commits it to
`bf/stage1` as one commit (`Spec: 16 S290`) before the crates' tests run and before wave 2's worktrees are cut. The
174 Rust files with old-layout XML written inline are rewritten by the group that owns each file, in its own wave
(section 4.5 lists the ones whose program file nobody changes, 4.5a every one by owner). FIXTURES (wave 3) fixes what the run reports, apart
from the files PINS owns.

## 7. Spec, map and Help

- The spec pages are written and approved; no group changes a statement. Questions go to the lead (section 12).
- HELP (wave 0) writes the Help from the spec. Before the user sees the build, the lead checks Help against the built
  program (living documents rule) and a small fix round follows if they differ.
- MAP (wave 3) brings every changed page's sections 2, 3, 4, 5, 10 and 11 to the code, closes the gaps the build
  closes (BF-G1 to BF-G40 that are stage 1), keeps the stage 2 and stage 3 gaps open, and updates the README counts.
  The glossary rows are written already; MAP checks them against the built words.

## 8. Temporary and one-time code

- Temporary code: none is planned. The switch is one batch with no bridge, and every old reader is deleted in the
  change that replaces it. A group that thinks it needs one asks the lead first (next free number after TMP-1242).
- The converter is one-time code, **OT-8** (working number: the earlier OT-1 to OT-7 were the Python program's; the
  lead confirms that none is in use). CONVERT adds the section "One-time code" to `claude/todo.md` with the entry: ref
  OT-8; what it does (finds files in the layout before the Binding Flow Editor, zips them, converts and checks them,
  offers the clean-up; converts old History entries in memory and old files opened from elsewhere); files and
  functions (`core/converter/`, `core/converter/testdata/`, `N/core/tests/convert_fixtures.rs`,
  `ui/convert_window*.rs`, `qml/ConvertFilesWindow.qml`, `qml/MainConvert.qml`, `app/converter_host.rs`, the start
  gate in `app/shell/start_steps.rs`, the old-layout branches in `ui/main_window/backend/profile_files.rs`,
  `core/history/restore.rs`, `core/history_profile.rs`, `core/recovery.rs`, `core/device_pack/read.rs`,
  `core/device_zip/actions.rs`, `app/shell/data_calls/profile.rs`, `GremlinError::OldLayout` and its helpers in
  `core/error.rs`, `profile_xml::is_old_layout` and the reader's 14-16 and shape branch in `core/profile_xml/read.rs`,
  the old-layout sentence in `core/device_pack/xml_error.rs`, LOAD's old-layout path in `core/profile_model/load.rs`,
  LIBRARY's "not made active" branches, `core/profile_diff.rs` and `app/history_host.rs` (in-memory conversion),
  `app/shell/start_steps/convert_tests.rs`, the update-window part of `test/behaviour/test_binding_flow.py`, the tray
  tooltip, the help topic `qml/help/update_files.js`); when it can go (when the user says so: a second person uses the
  program); status open.
- Every one-time line carries `ONE-TIME (OT-8): <what>`: `// ONE-TIME (OT-8): …` in Rust, QML and JS, and
  `# ONE-TIME (OT-8): …` in Python. `test/unit/test_one_time_code.py` (modelled on `test_temporary_code.py`) accepts
  both forms and fails on a comment with no entry.
- What stays after OT-8 goes: version 17 as the only readable version and its "only version 17" refusal, the `.gmap`
  "newer than 3" check, and the OSC `source.actions` list form (a converted file keeps it). `test_one_time_code.py`
  stays: it guards every later one-time entry.
- Before each release the lead lists the open one-time entries to the user.

## 9. The merge plan

- The lead merges into `bf/stage1` with `merge_branches.sh`, in these batches and this order (the compile check runs
  after each batch):

  | Batch | Branches | Why together or in this place |
  |---|---|---|
  | 1 | REG, FLOW, UNDO | additive; then checkpoint A |
  | 2 | FORMAT, TESTKIT, HELP | FORMAT needs FLOW's types; from here core does not compile until checkpoint B |
  | 3 | EDIT, DRAFT, LOAD | the model first |
  | 4 | ENGINE, RECORD, COND, TIMED | ENGINE and RECORD name each other's functions (3.6, 3.7); COND before LEAVES |
  | 5 | SHAPES, WAIT, LEAVES, LAYOUT | WAIT before LEAVES (LEAVES registers Wait's rule, template and writer, 3.4a); LEAVES deletes `plugin_table.rs` and the Reference action, and switches `action_feedback.rs` off `action_tree` |
  | 6 | SUMMARY, READERS, HISTORY, PACK, LIBRARY | READERS deletes `core/action_tree.rs` after LEAVES; PACK's row forms before CONVERT |
  | 7 | HEALTH, CONVERT | HEALTH deletes `action_name` after every core reader's owner is merged; CONVERT last; then checkpoint B |
  | 8 | FORMS-A, FORMS-B, CONTROLBOX | the ui tree editor and the Reference editor are deleted in the batch that switches their readers; FORMS-A's `Record` and `EditorWorld` change with FORMS-B's editor worlds, which read them |
  | 9 | FORMS-QML, EDBACK, EDFRAME, EDCANVAS | the editor |
  | 10 | API, APPREAD, ROWS-RUST, ROWS-BRIDGE, ROWS-QML, PAGEBACK | the bridges with the row calls they expose; PAGEBACK's `layout_profile.rs` with ROWS-RUST's `ui/binding_pages.rs`, which forwards to it |
  | 11 | SHELL, CONVWIN, OSC | |
  | 12 | E2E, CARRY, PINS | then checkpoint C |
  | 13 | REMOVE, FIXTURES, GUARDS, MAP | then checkpoint D |

- Deleting: a file is deleted in the batch that merges the last owner of its readers, or later. Once a batch is
  merged, no file a merged group changed may still use a deleted file. A reader in a crate that compiles only at a later
  checkpoint (an `app` or `ui` file before checkpoint C) is switched by its named owner in that later wave and listed
  as an expected error until then (section 3.4 names every such reader).
- After each batch, the compile check: fmt and the four clippy lines. While a crate is not yet complete (from FORMAT's
  merge to checkpoint B for core and actions, to checkpoint C for ui and app) the check is classified: an error in a
  file whose group is merged goes back to that group (one short resume) or to a small fixer; an error in a file of a
  group not yet merged, or in an old file a later wave switches, is expected and listed. The lead checks line counts
  after every batch.
- Checkpoints:
  - **A** after batch 1: the non-Qt crates compile, clippy and fmt are clean, and core's tests pass under Wine on the
    helper box. The actions crate's tests are not run until checkpoint B: REG's two-way tag test, which is one of
    them, would fail until WAIT and LEAVES are merged (Wait has no builder, Reference and Root no declaration).
    Tag `bf-s1-a`.
  - **B** after batch 7, in three steps: (1) the core and actions crates compile, clippy and fmt clean (helper box);
    (2) the fixture conversion run and its commit (section 6); (3) core's tests on the helper box under Wine and the
    actions crate's tests in `E:\RustBuild\j3` pass, except tests that read a fixture the run reported as not
    converted (listed; FIXTURES fixes them in wave 3). Tag `bf-s1-b`; wave 2's worktrees are cut from it.
  - **C** after batch 12: the whole workspace compiles in `E:\RustBuild\j3b`, clippy clean. Tag `bf-s1-c`.
  - **D** after batch 13: the ui and app crates compile again in `E:\RustBuild\j3b` (REMOVE's window placement
    change), the guards are green. Tag `bf-s1-d`.
- The helper box reviews each wave's merged diff read-only (one job per subject: engine, model, editor, pages,
  converter); its findings go to fixers before the next wave starts.
- At the end, once: the release build in `E:\RustBuild\j3` (every program file: main program, Device Helper,
  gremlin-ctl, Input Tester), `tools/deploy_batch.py` into the batch's own folder with the `.pdb` files; the full crate
  suites (workspace, ui, app); the full run `python test/run_tests.py --random-order` (this batch is very complex: the
  file format, the engine and two windows change); `tools/pyright_baseline.py`; the old-code proof (each new test
  that compiles on the pre-merge commit is run there under a hard time limit and must fail; a hang past the limit
  counts as its proof); `perf.latency` before and after with no editor open (16 S114); the window audit
  (`window_audit.rs` and `window_audit_flow.rs`); E2E on a test copy; the control API reference regenerated
  (`tools/control_api_reference.py --refresh`).
- The picture compare, scope not pixels: the program on a test copy (temporary USERPROFILE, repointed data paths) at
  the user's size, every window on a side monitor (the main screen is an OLED), screenshots of each window and compared
  side by side with the approved pictures that stage 1 covers: `01-main-window-device-bindings.png`,
  `02-main-window-ways-in.png`, `03-flow-editor-editing.png` (the docked panel in its stage 1 form: Find, Fits, Plain
  actions), `04-flow-editor-box-settings.png`, `05-flow-editor-running.png`, `07-flow-editor-overview.png`,
  `12-converter-before.png`, `13-converter-after.png`. Pictures 06, 08, 09, 10 and 11 are stages 2 and 3 and are not
  compared. A difference in what is shown (a missing part, a wrong word, a wrong order) stops the install; the look is
  checked against `flow-dme-style.png`. The Claim gate on an Xbox path (BF-G38) gets its picture before the build, and
  the Undo bar's words for an insert are checked here (P58).
- Then screenshots to the user. Install only on the user's word; no push, no CI until the user says so.

## 10. Risks

1. **The switch is all or nothing.** From FORMAT's merge to checkpoint B the core crate doesn't compile, and the Qt
   crates not until checkpoint C. Mitigation: additive checkpoint A first, the helper box's fast core check at B, the
   error classification in section 9, and the model and engine merged first in wave 1.
2. **ENGINE is the critical path and the hardest part** (one live object per box with re-entry, emit from timers, the
   pause path rule, releases after a mode change, Wait rounds and the Logical Device chain). Opus, its own tests first,
   a read-only review on the helper box at once after its merge.
3. **The fixtures.** 167 text files, 9 tracked packs, 174 Rust files and 5 Python files with inline XML hold the old
   layout (the scan of 4.5) (the code map's 29 packs are 9 in this tree). The converter converts the files; each owner rewrites inline
   XML; FIXTURES takes the rest. A converter bug would spread into every fixture: CONVERT's own tests and
   `same_meaning` run before the tool does.
4. **Open questions** (section 12) block the groups named under each. They are asked before wave 0 starts; the ones
   that block only wave 1 or wave 2 groups may be answered while wave 0 runs, before those briefs go out.
5. **New QML size.** The editor is the largest new QML owner; it is split from the first commit (the Device Mapping
   Editor's `VkbRigEditor.qml` is 1272 lines and is a pattern only).
6. **Speed with many bindings** (16 S103): the figure "without freezing" is not set. LAYOUT proposes a test figure on a
   500-binding fixture (layout time; frames per second at the window audit); the user approves it at the build.
7. **The live layer's cost** (16 S114, 06 S202): measured with `perf.latency` before and after, editor closed and open.
8. **Start-up order** (CONVWIN): the gate makes the profile opening a continuation; `show_tests.rs` pins the order as
   text. CONVWIN rewrites the pin; E2E runs the window on a test home.
9. **Writing users' files.** The converter moves and rewrites files. Every run uses a temporary USERPROFILE with
   repointed data paths; the Recycle Bin and Explorer are ports with fakes; real ports refuse by default.
10. **Merge conflicts** on shared files: one owner per file, merge-only lines (3.15), `action_ids.txt` regenerated by
    the lead and diffed against 3.11.
11. **Old-code proofs are few**: most new tests don't compile on the old code. Each report says why its tests fail
    today; the lead runs the proof only where the test compiles.
12. **PC load**: 19 agents without cargo at once (wave 2) is within the cap of 20; at most four heavy builds; the lead
    watches memory and CPU and starts the six wave 1 readers as the first engine groups finish if the PC is short.
13. **Two groups coding against each other in one wave** (ENGINE and RECORD; ROWS-RUST, ROWS-BRIDGE and ROWS-QML;
    the kinds' owners and LEAVES' registrations). Mitigation: every shared name is in section 3 (3.4a, 3.6, 3.7,
    3.16), and each pair is merged in one batch so the compile check sees both sides at once.

## 11. Agents and effort

There is no timing data for a feature this size. Figures below come from `claude/timings.md` where a row fits (named)
and are rough guesses otherwise.

| Wave | Agents | Opus / Sonnet / Haiku | Writers' time | Then |
|---|---|---|---|---|
| 0 | 6 (REG, FLOW, FORMAT, UNDO, TESTKIT, HELP) | 3 / 3 / 0 | rough guess 15-30 min (timings.md: "Opus new shared owner or feature: 10-16 min"; FORMAT adds a split, 5-15 min) | 2 merge batches, ~4 min per 5-8 branches (timings.md: merge) + helper box check about 2 min + compile fixes 5-20 min each |
| 1 | 18 (ENGINE, RECORD, COND, TIMED, SHAPES, LEAVES, WAIT, EDIT, DRAFT, LOAD, LAYOUT, CONVERT, SUMMARY, READERS, HEALTH, HISTORY, PACK, LIBRARY) | 10 / 8 / 0 | rough guess 30-60 min (nearest row: "Future wave 1: 39 writers … 72 agents, no cargo", 72 min with 7 at once) | 5 merge batches ~20 min, helper box checks, compile fixes (expect several in core), fixture conversion rough 5-10 min |
| 2 | 19 (EDBACK, EDFRAME, EDCANVAS, CONTROLBOX, API, APPREAD, FORMS-A, FORMS-B, FORMS-QML, SHELL, ROWS-QML, ROWS-RUST, ROWS-BRIDGE, PAGEBACK, CONVWIN, OSC; E2E, CARRY, PINS) | 5 / 14 / 0 | rough guess 30-60 min | 5 merge batches ~20 min, Qt compile checks in j3b ~4-10 min each round (timings.md: "compile check 9 … 10 min"), fixes 5-20 min each (timings.md: FIX-UIQT 20 min) |
| 3 | 4 (REMOVE, FIXTURES, GUARDS, MAP) | 0 / 2 / 2 | rough guess 10-20 min (docs and guard rows: 2-8 min each) | 1 merge batch ~4 min |
| End | lead + 1-4 fixers | | | release build ~2-6 min (timings.md checkpoint: warm-up 3m52s + rebuild 2m12s); full crate suites ~10 min; full run 8-10 min; window audit about 1 min; old-code proofs no timing data, rough 10 min; E2E rough 5-10 min; picture compare no timing data, rough 15-30 min |

Writers: 47 (18 Opus, 27 Sonnet, 2 Haiku). With read-only reviews (about 5) and fixers (about 10-20, from the
future build's ratio) Stage 1 is about 60-70 agent runs, near the code map's 45-55 estimate plus its fix rounds.
Whole stage, wall time: rough guess 4-7 h from wave 0 to screenshots (the design's earlier rough guess was 3-6 h).

## 12. Questions for the user, and details decided here

The lead puts these questions to the user before wave 0 starts, in this order and with these numbers (one stable
list: the numbers do not change while the user decides). The answer a) is the reading this contract is written to;
another answer changes only the briefs of the groups named under "Blocks". Questions 1, 8 and 18 ask only to confirm
a spec text fix that the user's earlier answers already settle.

**1. Confirm the text fix for Double Tap's points: two points, single and double?**

   Page 16 S48 lists "Double Tap's four" points, and 05 S191 lists Double Tap's old lists as "single / double /
   short / long". The user's answer 9 a) (page 16, answer table row 9) says "Each kind declares its points from
   today's lists", and today Double Tap has two lists: `single-actions` and `double-actions`
   (`actions/double_tap.rs:277-278`). Where a decision and a statement disagree, the decision wins.

   - a) Two points, **single** and **double**; the lead corrects "four" in 16 S48 and the list in 05 S191. This is
     what answer 9 a) already decided; it only fixes the text.
   - b) Four points (this would need a design for what the other two pass; nothing in the code has them).

   Blocks: REG, TIMED, CONVERT, FORMS-QML.

**2. Does each binding keep its own start, with its own Treat as?**

   04 S68 says "It should keep one binding start per device, input and mode", but 04 S69 gives each binding "its
   start ... and behaviour ("Treat as")", and 13 S71 makes a binding's id "its start". Today one axis can hold several
   bindings in one mode, each with its own Treat as and virtual button (an axis split into buttons): `Binding {
   root_action, behavior, virtual_button }` at `core/profile_xml.rs:140-146`. One start per control and mode could not
   keep that, and 16 S314 says the converter must not change "the same result for every press". Several page 16 lines
   were written for one start per control and mode: S118 ("in the order of its connections out of the control"),
   S134 and S192 ("connected from the control after its other connections"), and S85 (one control box's dialog).
   06 S197 counts "A binding is one numbered connection from a control's start in a mode", and 04 S76 orders "the
   bindings of one input" by right-click on a connection.

   - a) Each binding has its own start (a control's box) with its own Treat as, virtual button and Note; the starts of
     one control in one mode are ordered (`BindingId.n`). The lead rewrites 04 S68 as "one input entry per device,
     input and mode" (its second half, "a binding start with no connections out of it and no boxes placed for it is
     not written", stays as written), 06 S197 as "a binding is one start of a control in a mode", and 04 S76's
     binding half as "a control's bindings are reordered with Move Earlier and Move Later on the control box's
     right-click menu" (question 10). Insert on a row and a dropped Plain action connect from the first binding
     (n = 1) and make one when there is none. Why: it keeps every converted press the same (16 S314) and loses no
     behaviour (decision A).
   - b) One start per control and mode (the converter could not keep two Treat as settings on one control).

   Blocks: FORMAT, EDIT, ENGINE, RECORD, SUMMARY, API, CONVERT, EDBACK, ROWS-RUST.

**3. Where are a box's label and Activate on press / release edited?**

   Today they are edited in the tree editor's row: `qml/ActionNode.qml:58-69` (`editor.node.set.activateOnPress`,
   `.activateOnRelease`), the label field at `:284-295` and the trigger mode at `:315-334`; those ids go (13 S166).
   16 S83 says only that the settings editor "should hold only the action's own settings". Both are properties of the
   box's element (`action-label`, `activation-mode`, section 3.1).

   - a) The box settings dialog shows them above the form (the label as a text field), with the new ids
     `flowEditor.box.set.label`, `flowEditor.box.set.activateOnPress` and `flowEditor.box.set.activateOnRelease`.
     Why: they are the box's own settings and today's behaviour is kept.
   - b) Leave them out of stage 1 (they could then not be changed until a later stage).

   Blocks: EDFRAME, FORMS-A.

**4. May the contract name the five ids the spec doesn't name?**

   16 S58 gives the editor's File menu **Close** (Ctrl+W), 16 S83 the settings dialog's **OK** and **Cancel**, 16 S304
   the **Update Files…** button, and 16 S72 says "Double-clicking a **Claim** gate should open Module Setup for that
   device"; 13 S168-S177 and S184 give none of them an id, and the guard (13 S127) fails on a control with no id. The
   tree already has the forms: `deviceMap.window.close` (`N/app/tests/data/action_ids.txt:283`) and `message.cancel`,
   `message.ok`, `message.yes` (`:685-691`).

   - a) `flowEditor.window.close`, `flowEditor.box.ok` and `flowEditor.box.cancel` (the control box dialog uses the
     same two), `message.updateFiles`, `flowEditor.gate.open {start, gate}`. The canvas menu's rows and the Treat as
     question's answers use ids that exist (3.11). Why: each follows a form the tree already uses.

   Blocks: EDFRAME, EDCANVAS, CONVWIN.

**5. Should the editor share the Device Mapping Editor's side panel and shortcuts window?**

   Page 16 section 5 says the editor reads the Device Mapping Editor for "the look and patterns only; no shared
   components" (page 16, line 124). Copying `qml/SidePanel.qml` (367 lines) and `qml/ShortcutsWindow.qml` (136 lines)
   would make two owners of one job. `ShortcutsWindow.qml` is already generic (`:18`, wrapped by
   `qml/DeviceMapShortcuts.qml:9`); only `SidePanel.qml:8` is worded for the Device Mapping Editor.

   - a) Make both shared: `SidePanel.qml` loses its Device-Mapping-Editor-only words and that editor works as before;
     the lead rewrites page 16 section 5's row to "the look and patterns, and the shared side panel and shortcuts
     window". Why: one owner per job.
   - b) Copy them (two copies to keep alike by hand).

   Blocks: EDFRAME, PINS.

**6. Where do the row menu's Group, Groups and Order sections go?**

   16 S132 lists the shared menu "in this order: ... and **Delete actions…** (red, last)" and doesn't mention the
   Group, Groups and Order sections the menu has today (`qml/control_menu.js:431-450`). Today Delete actions… sits in
   the Row section before them (`qml/DeviceBindingsPage.qml:812-817`) and Clear Name is in the Row section
   (`control_menu.js:427-429`).

   - a) **Delete actions…** is the last of the listed items; the Group, Groups and Order sections stay below it, as
     today. Why: S132 sets the order of the items it lists, and the other sections keep their behaviour.
   - b) Remove the Group, Groups and Order sections from the row menu.

   Blocks: ROWS-QML, PINS.

**7. How are old files outside the data folder updated?**

   16 S277 lists the data folder's old files, 16 S286 zips every original "with its place under the data folder, so
   that unzipping the zip over the data folder puts the old files back exactly", and 16 S289 moves the originals into
   one **Old layout (before Binding Flow)** folder "in the data folder". The profiles and Device Library folders are
   settings that can point elsewhere (`profiles-folder`, `device-library-folder`: `core/data_folder.rs:280,387`), and
   the last profile can be on another drive. 16 S303 covers a file opened from outside the data folder: "convert the
   file in its own place ... Its original goes into the zip only: no Old layout folder is made".

   - a) The start scan covers every folder the program's settings name (Profiles, the Device Library, recovery
     copies, the modules folder with OSC's file), wherever it points. A file under the data folder follows S286 and
     S289 as written. A file in a folder set elsewhere, and a last profile anywhere else, follow S303: converted in its
     own place, its original into the zip only, under the folder's name (`Profiles/…`, `Device Library/…`), with no
     Old layout folder and no clean-up. Why: it breaks neither S286 nor S303 and lists every file the program reads.
   - b) List only the data folder; a file elsewhere is updated when it is opened (S303's one-file window).

   Blocks: CONVERT, CONVWIN.

**8. Confirm that connecting a control from the Setup tree comes with stage 2?**

   13 S172 is tagged stage 1 and names `flowEditor.connection.fromSetup`, which needs an open end; 16 S204 (a control
   dragged onto an open end) and the glossary's "open end" (`claude/glossary.md:280`) are tagged stage 2, and 01 S66
   says nothing is shown that has nothing behind it.

   - a) It comes with stage 2; the lead corrects 13 S172's stage tag for that id. Why: S204, answer 44 and 01 S66
     already settle it.

   Blocks: EDBACK, EDCANVAS.

**9. How does a person start a binding on a control that has none, inside the editor?**

   Answered a) by the user.

   The Setup tree lists **Not bound** controls (16 S62), but picking a control "should show only that control's paths"
   (16 S63) and "Every path should start with its control" (16 S70), so a control with no binding shows nothing; a
   control dropped on empty chart does nothing (S63), and the drop onto an open end is stage 2 (S204). Section 3.10
   has no call that makes a start, and 13 S172-S174 have no id for it. Today a binding can be made in stage 1 only from
   the pages (Insert) and the API (`bindings.add`), so 16 S11 ("two controls feed one Smart Toggle") can be drawn only
   when both controls already have bindings.

   - a) Picking a control with no binding in the shown mode draws its control box with an empty out point, not saved
     until something is connected (04 S68). Dragging from that point, or Insert after it, makes the binding as one Undo
     step, with the id `flowEditor.binding.add {device, control, mode}`. Why: the editor can then build everything the
     pages can.
   - b) In stage 1 bindings are made only from the pages and the API; the editor connects only what is bound.

   Blocks: EDBACK, EDCANVAS, EDIT.

**10. How does a person reorder a control's bindings once the tree editor goes?**

   Answered a) by the user.

   This follows question 2 a). `editor.binding.move` goes (13 S166). 04 S76's "right-click a connection › **Move
   Earlier**" moves connections, and under question 2 a) a control's bindings are starts, not connections. That leaves
   only `bindings.move {id, to}` (13 S72).

   - a) The control box's right-click menu gets **Move Earlier** and **Move Later** among that control's bindings in
     the mode, with the ids `flowEditor.binding.moveEarlier` and `flowEditor.binding.moveLater`; 04 S76 is reworded as
     question 2 a) says. Why: the person keeps a way to do what the tree editor did.
   - b) Only the API reorders bindings in stage 1.

   Blocks: EDBACK, EDCANVAS.

**11. What does the OSC Feedback editor show for a row that names several copies?**

   16 S311 and S312 make the converter write every copy's id into a Feedback row ("on when any copy is on"); section
   3.13 writes them as `actions: [ids]`. Nothing says how the person sees or edits such a row in
   `qml/OscFeedbackEditor.qml` (`ui/osc_feedback_window.rs`).

   - a) The row shows the first copy's box name with "(+n copies)"; choosing another action replaces the list with
     that one id; a clean keeps the list. Why: the row stays readable and editable with no new control.
   - b) The row is read-only until the person picks one action.

   Blocks: OSC.

**12. What are Dual Axis Deadzone's two points called on screen?**

   16 S48 lists no points for Dual Axis Deadzone. Its lists today are `output1-actions` and `output2-actions`
   (`core/usages.rs:167`), and the form keeps only **First axis** and **Second axis** (16 S16). Point names are
   on-screen words, which the user decides (decision K).

   - a) **first** and **second**, matching the form's First axis and Second axis. Why: one pair of words for one
     box.
   - b) **output 1** and **output 2**.

   Blocks: REG, SHAPES, CONVERT, EDBACK.

**13. Confirm which control ends a Hold loop when two controls feed one Wait box?**

   16 S10 and S14 let two controls feed one box. 16 S33 says Hold goes on "until the control that started the loop is
   released", and S38 says a press that reaches a running loop is ignored under Hold, stops it under Toggle and is
   queued under Count.

   - a) The control whose press started the loop (the first press while no loop runs) owns it: only its release ends
     Hold, even after a mode change; any press that reaches the box stops a Toggle loop (S38). Why: it is S33 and S38
     read together, with nothing added.

   Blocks: WAIT, ENGINE.

**14. What does the Claim gate show on a path that ends only at an Xbox pad?**

   16 S71: "The second gate, **Claim**, should say "claimed: <device>" or "not claimed"." Gap BF-G38 (page 16 section
   10) leaves the Xbox case open, and Xbox output has no claims. The record already has the case:
   `ClaimStep::NoClaimStep`, "Every output is an Xbox output: Xbox outputs have no claims"
   (`core/wiring/path_record.rs:65-66`).

   - a) The Claim gate is not drawn on such a path; a path with a vJoy output too shows the vJoy claim. Why: Xbox
     output has no claims, so a gate there would show a rule that doesn't exist.
   - b) The gate is drawn and says "no claim needed (Xbox)".

   Blocks: SUMMARY, EDBACK, EDCANVAS.

**15. Are a shared Map to vJoy and a shared Map to Logical Device one box after the update?**

   16 S307 makes one box per place for a shared action that "keeps a memory of its own", and 16 S309 one shared box
   for "one shared action that keeps no memory (a Map to vJoy, a key)". Map to vJoy's run object keeps whether its
   button is held and a relative axis loop (`actions/map_to_vjoy.rs:74-81`), and Map to Logical Device keeps a relative
   loop (`actions/map_to_logical_device.rs:41-48`); both are for the one output control the box writes. Condition,
   Change Mode's Cycle and Split Axis keep a memory per place too (`condition.rs:531`, `change_mode.rs:44`,
   `split_axis.rs:22`) and are marked as keeping one (3.4).

   - a) Keep S309 as written: Map to vJoy and Map to Logical Device are one shared box with several connections in.
     Why: both places wrote the same output control before, so the held flag and the loop describe that control and
     every press gives the same output.
   - b) Treat them as keeping a memory: one box per place.

   Blocks: REG, CONVERT.

**16. Is a box that no binding reaches, added while everything is shown, recorded in History?**

   08 S142 says "A box no control reaches ... is recorded under the binding and mode it was placed in (04 S14)". A box
   added on empty chart while everything is shown has a mode lane but no binding (`<lane mode>` with no `binding`,
   3.1), and History keeps one entry per input (08 S2).

   - a) It gets no History entry until a connection reaches it; from then on it is recorded with that input. Adding
     and deleting it are still Undo steps. Why: History stays one entry per input, as 08 S2 says.
   - b) History gets a mode-level entry for boxes no binding owns.

   Blocks: HISTORY, DRAFT.

**17. In which lane is a box drawn when bindings of two modes reach it?**

   16 S69: "A binding should be drawn in the lane of the mode it lives in." 16 S12 lets one press reach a box by two
   connections, also "a release that reaches both modes' bindings", so one box can be reached from bindings in two
   lanes.

   - a) In the lane of the first binding that reaches it, in Manage Modes' order (or of its `<lane mode>` when
     nothing reaches it); the other lane's connection crosses into that lane, and the box carries the "shared" mark of
     `chart_json`. Why: one box is drawn once, and the order is the one the person already sees.
   - b) The box is drawn in each lane that reaches it, each drawing marked as the same box.

   Blocks: LAYOUT, EDBACK, EDCANVAS.

**18. Confirm the stage 1 part of the docked panel's ids?**

   13 S176 is tagged stage 1 and declares `flowEditor.library.filter {show?, level?, fits?, find?}` and
   `flowEditor.library.open`. Page 16 S157 says "In stage 1 the panel should show the **Find** box, the **Fits** line
   and the **Plain actions** group only", and S161 gives a row no (i) in stage 1.

   - a) In stage 1 only `flowEditor.library.select`, `flowEditor.library.filter {find?, fits?}` and
     `flowEditor.flow.insert` are declared; `show`, `level` and `flowEditor.library.open` come with stage 2, and the
     lead corrects 13 S176's stage tag. Why: page 16's own stage split already decides it.

   Blocks: EDBACK, EDFRAME, MAP.

**19. Confirm how 16 S118 and S85 read under question 2 a)?**

   Put to the user 19:45; answered a) at 19:53 ("approved as recommended").

   Question 2 a) gives each binding its own start, ordered by `BindingId.n`, and names the rewrites of 04 S68, 06 S197
   and 04 S76. Two more page 16 lines were written for one start per control and mode: S118 shows a control's small
   paths "in the order of its connections out of the control (16 S19)", and S85 edits Treat as, the virtual button
   and the Note "in the control box's own settings dialog (double-click the control box)". Under 2 a) a control with
   two bindings has two starts, each with one set of connections and its own Treat as.

   - a) The lead rewrites S118's order as "in the order of the control's bindings (the order Move Earlier and Move
     Later change), each binding's path in the order of its connections", and S85 as "each binding's start is drawn as
     the control's box and has its own settings dialog (double-click it) for that binding's Treat as, virtual button
     and Note". Why: it says what question 2 a) already decided, with nothing added.
   - b) Leave S118 and S85 as written and read them per binding, with no text change (the spec then says one thing
     and the build does another).

   Blocks: SUMMARY, ROWS-RUST, ROWS-QML, EDBACK, EDFRAME, CONTROLBOX.

**20. Does the plugin link move from the root action to the binding's start?**

   Put to the user 19:45; answered a) at 19:53 ("approved as recommended").

   15 S10 says a binding made from a plugin keeps its link "(a property on the binding's root action holding the plugin
   id and the command id)". Under question 2 a) the root action is gone and a binding is a start (3.1), so the link has
   no root to sit on. Today the link is the root's `plugin-command` property (`core/search_index/profile_rows.rs:55`,
   `actions/gmap_write/root.rs:26`).

   - a) The link is the attribute `plugin-command="<plugin id>:<command id>"` on the binding's start (`<binding ...
     plugin-command="...">`, 3.1); the lead rewords 15 S10's "on the binding's root action" to "on the binding's
     start". Why: the link stays with its binding through load, save, Undo, Export / Import Device and the Library, as
     S10 says, and nothing else in S10 changes.
   - b) Drop the link: a binding made by a plugin keeps no record of where it came from (15's `linkedBindings()` and the
     plugin's "changed" check, S20, would go).

   Blocks: FORMAT, CONVERT, API, READERS, PACK, LEAVES.

### Details decided by the contract

Small details, decided here; the lead records and reports them, and the user may change any:

1. The version 17 element and attribute names (3.1); places in whole chart units; the order of connections kept by
   their order in the file.
2. The Chain's step count is the property `steps`, at least 1, and a new Chain has 1 step, as today's template has one
   `chain-0` (answer 9's "Steps: 3" is read as the form's example); Hat as Buttons keeps `button-count`.
3. Wait's property names and its new box's 200 ms, Hold and Count 2.
4. The refusal sentences for a box connected to itself and for a box that already gets another type (3.5); the user
   log line for a left-out loop (3.6); the sentences for selecting a box by a label that no box or several boxes have
   (3.14).
5. The chart's stop words are "stopped here: " followed by the Path row's words (16 S109's example is an example).
6. A box nothing reaches records its lane and binding in `<lane>`.
7. The OSC row's `actions` list form (3.13).
8. The converter's per-file order (3.13).
9. The code name `convert` for the update window (the Check for Updates window is already called the Update window).
10. The registry also carries each kind's form and icon, and `has_feedback_state` for test mode's screens.
11. An undeclared kind (an unknown kind, a test kind) accepts every input and shows the points its connections name.
12. Every box has one size in the layout (`BOX`, 160 by 56 chart units); long names are elided.
13. The editor's two panels are kept in the Device Mapping Editor's `side-panels` setting under the ids `flow-setup`
    and `flow-library`; the last filter and Follow Presses are kept in the window memory.
14. Press to find in the editor polls the hardware every 50 ms while the window is open, as the Device Mapping
    Editor does.

## 13. Where each stage 1 statement is built

Page 16 (S numbers), by group: S1, S2 EDIT, FLOW; S3 FORMAT, LOAD; S4 READERS, SUMMARY, HISTORY, PACK, LIBRARY, API,
APPREAD, PAGEBACK (CARRY proves it); S5 FORMAT, LOAD, ENGINE; S6-S9 EDIT; S10-S14 ENGINE, TIMED; S15 EDIT, LEAVES,
REMOVE; S16 SHAPES, DRAFT, FORMS-B, FORMS-QML; S17-S19 ENGINE, SHAPES, COND; S20, S21 EDIT, EDCANVAS; S22 ENGINE; S23
SHAPES, EDIT, FORMS-QML; S24 FLOW, EDIT, API; S25 LOAD, HEALTH; S26 ENGINE; S27 READERS, LOAD; S28 ENGINE, WAIT;
S29-S39 WAIT (S36, S39 with ENGINE); S40 ENGINE; S41-S43 COND, ENGINE; S44 EDIT, COND, LOAD; S45 FORMS-B, FORMS-QML, EDFRAME; S46
EDBACK, EDCANVAS, FORMS-QML; S47-S50 REG and every list owner, GUARDS; S51 FORMS-A, EDBACK, ROWS-RUST; S52 FORMS-QML; S53 DRAFT,
FLOW; S54-S66 EDFRAME, EDBACK; S67-S76 EDCANVAS, EDBACK (S70, S71, S73, S75 texts SUMMARY); S77-S82 EDCANVAS, EDBACK, EDIT; S83-S87 EDFRAME, EDBACK, DRAFT;
S88-S91 UNDO, ROWS-RUST, EDBACK; S92-S95 EDBACK, EDFRAME, UNDO; S96-S98 EDIT, UNDO, HISTORY, DRAFT, PACK, LIBRARY;
S99-S104 LAYOUT, EDCANVAS, EDBACK; S105-S106 EDBACK, EDCANVAS; S107-S114 RECORD, EDBACK, EDCANVAS; S115 ROWS-QML,
SHELL; S116-S123 SUMMARY, ROWS-QML, ROWS-RUST (S121 with LAYOUT); S124-S126 ROWS-QML, ROWS-RUST, REMOVE; S127-S131 FORMS-QML, FORMS-A,
FORMS-B, EDFRAME, LEAVES, REMOVE; S132-S138 ROWS-QML, ROWS-RUST (S135 with FORMS-A and EDBACK); S139-S144 SHELL; S147 SHELL, ROWS-QML; S148 HEALTH,
SHELL; S149 ROWS-QML, ROWS-RUST, ROWS-BRIDGE, SHELL; S150 ROWS-QML, SHELL, FORMS-QML, REMOVE (the lead's id list); S153, S156-S161,
S167, S189, S190, S199, S200, S202, S203, S210 (their stage 1 parts) EDBACK, EDFRAME, EDCANVAS; S277-S285 CONVWIN,
CONVERT; S286-S292 CONVERT (S288 with CONVWIN); S293 CONVERT, CONVWIN, LOAD; S294-S301 CONVWIN, CONVERT; S302 CONVERT, HISTORY; S303-S305 CONVWIN,
PACK, LIBRARY; S306 HISTORY, CONVERT; S307-S310 CONVERT; S311-S313 CONVERT, PACK, OSC; S314 CONVERT, E2E.

The changed pages: 01 S9, S263-S268 CONVWIN; S53 FORMS-A; S57 EDFRAME, CONVWIN; S58, S65, S67, S68, S167, S255-S260
SHELL; S66, S261 EDFRAME; S143 UNDO and ROWS-QML (the Undo bar's words); S164 READERS; S197, S269-S272 HEALTH.
04 S1, S14, S25, S31, S68, S69 FORMAT; S9, S11, S12, S73, S74 DRAFT; S22, S106, S107 CONVWIN; S26, S32, S105, Q7 LOAD;
S43, S44, S46, S70, S71, S72, S76 EDIT; S49, S103 UNDO; S94, S104 HISTORY; S108 CONTROLBOX. 05 S3, S4, S6, S8, S135
FORMS-A; S11 HELP; S12, S16, S17, S20, S74, S126, S131, S142 ROWS-QML (S16, S17, S142 with SUMMARY); S21, S22, S26,
S27, S34, S41, S62, S63, S65, S66 DRAFT (S26-S30, S32 with EDFRAME); S121 ROWS-QML, ROWS-RUST; S194 DRAFT, EDBACK,
EDFRAME; S35-S37, S40 UNDO; S43, S46, S193 CONTROLBOX;
S45, S138 SUMMARY; S47, S71, S144, S164 EDIT; S48, S127 ROWS-RUST; S49, S191 FORMS-QML; S56, S89, S120, S152, S192
SHAPES; S64, S67, S69, S107 LOAD; S80, S81, S95, S99, S101 ENGINE; S80a, S195 COND; S90, S91 TIMED, WAIT; S92, S190
WAIT; S108 HISTORY; S156, S157 PAGEBACK; S189 EDFRAME. 06 S20, S30, S35, S36, S38, S94, S94a, S100, S104, S198, S199
ENGINE (S20, S30, S36, S38, S65, S94a with WAIT); S200 FLOW, READERS; S46 COND; S81 ENGINE; S83 UNDO, ROWS-RUST; S84 EDFRAME, DRAFT; S196,
S197, S201-S203 RECORD (S202, S203 with EDBACK). 08 S2, S3, S15, S30, S40, S141-S146, BF-HIST-PLACES HISTORY; S49,
S55, S60, S64, S68-S71, S121, S124, S132, S148, S151 PACK; S90, S95, S98 READERS; S147, BF-LIB-PLACES LIBRARY. 09 S10,
S12, S129, S130, S135, S197 ROWS-QML; S26, S27, S131, S156 ROWS-RUST; S48 FORMAT; S157, S158, S198 OSC (S158 with
PACK); S195, S196 EDFRAME and every QML group. 10 S79 SUMMARY, LIBRARY; S82, S87 LIBRARY; S85, S86 CONVWIN, LIBRARY.
13 S10, S68, S71, S72, S74, S83, S187, S188 API (S68 with CONVWIN and DRAFT, S74 with HEALTH); S120, S127 the lead (ids) and GUARDS; S147 RECORD; S150 HISTORY;
S161, S168-S177 EDBACK, EDFRAME, EDCANVAS (S161's closed update window SHELL; S176 per question 18); S162 SHELL; S163, S164 ROWS-QML, ROWS-RUST; S166 the groups named in 3.11;
S167 FORMS-QML; S184-S186 CONVWIN. 15 PLG-PANE-CHECK ROWS-RUST, ROWS-BRIDGE, API. Glossary rows: HELP and MAP check them.
