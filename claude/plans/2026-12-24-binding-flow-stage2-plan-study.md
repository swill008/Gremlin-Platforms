# S2-PLAN: Binding Flow stages 2 and 3, grouped for contracts

Study helper S2-PLAN for the Claude master, 2026-12-24. Read-only. Nothing here is approved to build, and no design question is decided here. Each question is listed with options.

**Inputs.** The merged tree `bf/stage1-c` at 29b0aca2b, read-only copy at `/var/tmp/aibox-scratch/master/s2/tree`. The copy has no `.git`, so the commit id is the lead's. File:line references are to that copy. Paths `core/`, `actions/`, `app/`, `ui/` mean `native/crates/<crate>/src/`; `qml/` and `test/` are at the root. The spec is `claude/program-map/*.md`. The Stage 1 shape comes from `review/stage1-contract.md` (sections 1, 2, 9, 11) and `review/wave2-addendum.md` (table of contents).

**How the statements were found.** Every `- **S<n>**`, `- S<n>` and `- S<n>.` statement on the 15 map pages was parsed, wrapped lines included. A statement is in this plan when:
- one of its tags names BINDING-FLOW stage 2 or stage 3 (156 statements: 128 pure tags `(not built yet: BINDING-FLOW stage 2|3)` plus 8 mixed wordings such as "stage 1 for Plain actions, stage 2 for flows"); or
- it is tagged stage 1 but its text says a part comes with stage 2 or 3 (15 statements, marked "stage 1 (mentions N)").

That gives **171 statements**. Lines that are not statements (the entry-points table, gaps, decision rows, glossary rows) are listed in Appendix B. Hits for other projects that also use the words "stage 2" (PYSIDE-WRAPPERS, the Sensitivity window's plan 2) and the other "not built yet" wordings (tour build waves, batches Q and R, SF3, SAVE-WAIT and so on) are excluded. They are counted in Appendix C.

**Status of Stage 1 (UNSURE).** The 437 stage 1 tags are still "not built yet" on every page. The map says the wave 2 code is "written, not yet compiled". The review queue shows C dry-run fixers still working on 29b0aca2b (queue row 74). So every group below starts from Stage 1 **after** its end-of-stage build and tests pass. The design also says each stage is built, installed and checked by the user before the next one starts (design section 10, "the user's choice"). So stage 3 groups (F, G) come after stage 2, even though their code needs only Stage 1.

## Summary

| Group | Stages | Statements | What exists tonight | What's missing | Size (Stage 1 yardstick) | Depends on |
|---|---|---|---|---|---|---|
| **A. Library store and the `.gflow` file** | 2 | 9 (8 stage 2, 1 mixed) | Device Library folder and its Move (`core/data_folder.rs:279`, `core/library/move_to.rs:205`); the one id walker (`core/flow/xml.rs:197 for_each_id`, `:213 remap_ids`); place stripping (`core/flow/places.rs:13`); the unreadable-file pattern (`core/library/access.rs:122-128`) | no store, no folder, no `.gflow` reader or writer, no flow type (open ends), no origin (Built-in, Mine, Imported), nothing to leave out of Save Diagnostics | ~2 writer groups (like FLOW plus LIBRARY): 5-7 new files, 4-6 changed, 3-4 test files | Stage 1 only |
| **B. Action Library window and docked panel** | 2 | 29 (18 stage 2, 9 mixed, 2 mentions) | stage 1 panel: `ui/flow_editor_window/library_panel.rs` (121; Plain actions only), `qml/FlowLibraryPanel.qml` (278), `flow_actions.js:311-339` (`library.select`, `library.filter`, `flow.insert`); registry facts for the details (`core/action_registry.rs:62-90`); a slot in `qml/main_commands.js:141` | no window and no `tools.actionLibrary`; no Built-in, Mine or Imported groups; no Show, Level, (i) or Open Library; no item menu (rename, describe, duplicate, delete); no "How it flows" drawing; pins that stop it: `test/unit/test_open_ids.py:194`, `test_help_show_links.py:337`, `test_flow_editor_ids.py:61-67` | ~4 writer groups (like EDBACK + EDFRAME + part of SHELL): 10-14 new files, 12-15 changed, 6-8 test files | A |
| **C. Making flows: Save as Flow, Import, Export** | 2 | 14 (12 stage 2, 2 mentions) | the editor's selection (`ui/flow_editor_window.rs:325 selection_json`); file-dialog and Explorer-drop patterns (`qml/WindowDeviceLibrary.qml:1146-1185`); hidden stage 2 menu rows (`qml/FlowMenuBar.qml:8`) | the selection-to-flow cut (open ends, numbering), the Save as Flow box, the name-clash question, Export and Import, the `.gflow` drop, ids `flowEditor.flow.save/import/export`, `actionLibrary.importFlow/export` | ~2 writer groups (core cut + editor UI): 4-6 new, 5-7 changed, 3-4 test files | A; B for the Mine list and window drop |
| **D. Inserting a flow or item, and the drags** | 2 | 32 (21 stage 2, 8 mixed, 3 mentions) | insert of a Plain action (`ui/flow_editor_window/edits.rs:525 insert_item`, `:470 make_box`, `:374 target`); the one Undo step (`core/profile_model/undo_record.rs:658 record_step`); Device Pack and Copy plans (`core/device_pack/plan.rs:33`, `wires.rs:29 plan_wires`, `core/library_copy/plan.rs:352`); the Before box (`qml/LibraryBefore.qml`, 215); red outputs on the chart (`chart.rs:655-660`); the canvas drop (`qml/FlowCanvas.qml:574`); page Insert by kind (`ui/binding_pages/control_layout/flow_calls.rs:62`) | multi-box insert with new ids, places and open end 1; a plan built from a flow's boxes (today's plans read packs and configurations); the insert title and lines in the Before box; mode creation inside the insert's Undo step; library drop on page rows; Setup control onto an open end (`flowEditor.connection.fromSetup`); cross-window drag | ~4 writer groups (like PACK + EDBACK edits + ROWS-QML/ROWS-RUST slices): 6-8 new, 15-20 changed, 6-8 test files. **Largest stage 2 group** | A, B (rows to drag), C (open-end rules shared) |
| **E. Starter set (nine built-in flows)** | 2 | 3 | nothing: no built-in flow, no text; all nine use existing kinds plus Wait (registry `test/golden_files/action_registry.json`) | the nine flows, four texts each, Level and Fits tags, pictures for the user first (BF-G39, answer 43), one behaviour test per flow | ~1 writer group plus the lead's drafts and the user's look: ~9-11 data files, 1-2 code files, 1-2 test files (~10-20 tests) | A (format); D (insert) to test them in a profile |
| **F. Preview** | 3 | 53 (52 stage 3, 1 mention) | own observer list per wiring (`core/wiring/runtime.rs:42-55 ObserverSet`, `:166 build_with_observers`); recording outputs (`core/output.rs:1011`, `:1045`, `HostRecorder` `:600`); `InputStateTable` (`core/wiring/state.rs:82`); per-wiring mode, pause and Load Profile requests (`core/wiring/dispatch.rs:130-152`); left-out list (`core/wiring/graph/build.rs:52`); the live layer (`app/flow_editor_host/live.rs`, `ui/flow_editor_window/lights.rs`) | the Preview engine (build only, own thread, rebuild per edit, release all); global-state guards (`actions/src/action_state.rs:25 REGISTRY`, `actions/src/macro_action.rs:622 PLAYING`); stop Preview before any Run start; the would-send and Not in Preview lists; Preview bar, press, slider, hand states, mode picker; 7 ids | ~5 writer groups (like ENGINE + RECORD + EDBACK + EDFRAME slices): 10-12 new, 15-18 changed, 6-8 test files plus a guard over every registered kind. **Largest group** | Stage 1 only; by the user's stage order after stage 2 |
| **G. Logic checker (hints)** | 3 | 31 (24 stage 3, 7 mentions) | Health's Used twice (`core/health.rs:910-955`, private, inherited rows counted at `:777-812`); graph walks (`core/flow/graph.rs:192 reach`, `:226 covered_by`, `:270 starts_reaching`, `:369 on_paths_to`); registry facts `keeps_memory`, `is_timing_box` (`core/action_registry.rs:77,80`); the box mark slot (`chart.rs:660-662`, `qml/FlowBox.qml:134-140`) | the checker module and its five hints; a box-level answer from Used twice; the ignored-hint field in the profile and its History skip; marks, "Hints: n", next and previous, Ignore and Show Ignored; 5 ids | ~3 writer groups (like HEALTH + a FORMAT slice + an EDBACK/EDFRAME slice): 5-7 new, 10-12 changed, 4-5 test files | Stage 1 only; touches D (open ends unreached, S193) and F (S275) |

Total: **7 groups, 171 statements**. Stage 2 is A-E (87 statements, ~13 writer groups). Stage 3 is F-G (84 statements, ~8 writer groups). Each stage adds its own test-only, guard and map groups, like Stage 1's E2E, PINS, GUARDS and MAP.

The design's own figures (design section 10) are "Stage 2 ≈ 11 agents" and "Stage 3 ≈ 8 agents". For Stage 1 the design said 33 agents, then 45-55. The contract then had 47 writers, plus about 5 reviews and 10-20 fixers. So the design's stage 2 and 3 figures are likely low (UNSURE).

**Order.** A first, because it holds the data. Then B, C and D can start together if the shared names are fixed in the contract (like Stage 1's section 3). Merge B before D: D's drags start on B's rows. E needs A's format. Its behaviour tests need D's insert, so it merges last in stage 2. F and G need nothing from stage 2 and can be one stage 3 contract or two. G's S193 (an inserted open end shows hint 4) and S275 (hints unchanged with Preview on) are cross-checks to add once D and F are in.

**Shared by every group** (one owner each in the contract):
- `native/crates/app/tests/data/action_ids.txt` (1134 lines). The stage 2 and 3 ids are not in it. Gap BINDING-FLOW-13-IDS (13:518) covers stages 1-3, and BF-W1-4 says the file still needs regenerating with cargo.
- `qml/flow_actions.js` (342 lines, 47 ids).
- Help: a new `qml/help/action_library.js` (planned on 16:58); `qml/help/binding_flow_editor.js:358` already has a stage 1 topic "The Action Library panel".
- Glossary rows tagged stage 2 or 3: `claude/glossary.md` 101, 265, 285, 288, 289, 290, 291, 296.
- `claude/control-api-reference.md` (regenerated).
- The approved pictures for stages 2 and 3: `06-flow-editor-preview.png`, `08-flow-editor-hints.png`, `09-flow-editor-insert-flow.png`, `10-flow-editor-save-flow.png`, `11-action-library-window.png` (Stage 1 contract section 9 left them out of the compare).

## A. Library store and the `.gflow` file (stage 2)

The data under every other stage 2 group: where items live, what a flow holds, how the file reads and writes, and Built-in, Mine and Imported.

### Statements

| Page | S | Line | Stage | Gist |
|---|---|---|---|---|
| 01 | S212 | 749 | stage 2 | Save Diagnostics parts list; the Action Library's items (Mine, Imported) are not one of the parts (stage 2 part; question 41 a). |
| 01 | S124 | 792 | mixed 1+2 | Data folders; the Action Library folder beside the Device Library's, no setting, follows its moves, re-read on focus (stage 2 part; Old layout folder is stage 1). |
| 10 | S84 | 266 | stage 2 | The Action Library's items and flows should be kept in a folder of their own named Action Library, one file per item, in the same parent folder as the Device Library's fo... |
| 16 | S169 | 658 | stage 2 | Built-in flows should ship with the program, read-only: they can't be renamed, edited, deleted or moved, and they have no file in the Action Library folder. |
| 16 | S170 | 662 | stage 2 | Mine and Imported items should be kept as one '.gflow' file each in the Action Library folder. |
| 16 | S175 | 691 | stage 2 | The Library's own files should not be locked while the profile is running: browsing, Find, Duplicate to Mine, Rename, Edit Description, Delete, Export Flow, Import Flow a... |
| 16 | S176 | 697 | stage 2 | An item's file that can't be read (damaged, not a flow file, or from a newer version of the program) should be left out of the list with one line in the log and kept on d... |
| 16 | S180 | 721 | stage 2 | A flow should hold the selected boxes with their settings and, where they were moved, their places; the connections between selected boxes with their numbers (16 S20); an... |
| 16 | S182 | 734 | stage 2 | A flow should never hold a link to a program or a profile. |

Cross-references: S184 (what an exported file holds) is in C but sets the format; S188 (a flow never stays linked to its source) is in D; S165 and S208 (built-in texts and content) are in E; S173 and S174 (Duplicate, Delete) are in B and use this store.

Other tagged lines: the folder row in the Device Library's file table (10:39, "`<data folder>\action library\` ... not built yet: BINDING-FLOW stage 2"); the page 10 change note (10:91: "the Action Library folder row above (stage 2; `app/src/library_wiring.rs` names the Device Library's folder, line 718)"); gap BF-G28 [2] (16:1165: fixed folder, no setting, answer 45); gap BINDING-FLOW-LIB (10:369, stages 1 and 2); 01 gap BINDING-FLOW-01-UNBUILT (01:1082: "Stage 2: ... the Action Library folder"); owns rows on 16:145-146 (items, and the window's Show and Level in program settings).

### What exists tonight

- **Owner (planned):** page 16 section 2 names a new "Action Library store (C9)": one file per item, `.gflow` read and write, a fixed folder beside the Device Library's that moves with it (16:55). No file exists. `grep -i gflow` finds nothing in program code.
- **Folder seams:**
  - `core/data_folder.rs:279-281` `library_dir()` gives the Device Library's folder (setting `device-library-folder`, default "device library"). There is no Action Library sibling yet.
  - `core/library/move_to.rs:205` `Library::move_to` is the Device Library's Move… It copies files, then switches the folder, through `app/library_wiring.rs:708-722` `move_folder`, which writes `device-library-folder`. S84 and S170 need the Action Library folder to move in the same step.
  - The settings row is `core/settings_registry/table/actions_global.rs:432`. Per S84 the Action Library gets no setting of its own.
- **Format seams:**
  - The one id walker and remapper is `core/flow/xml.rs:197` `for_each_id` and `:213` `remap_ids`, with `id_names`. Places are stripped by `core/flow/places.rs:13` `strip_places`.
  - Box XML is written by the version 17 writer in `core/profile_xml/write.rs` (`Written::of`; see BF-W1-24) and read by `read.rs`.
  - A flow is a set of version 17 boxes and connections plus open ends. No type for open ends exists. `core/flow.rs` holds `BoxConnection`, `Place`, `Lane`, `StartRef`, `OUT` only.
- **Unreadable-file pattern (S176):** `core/library/access.rs:122-128`. An unreadable `library.json` becomes `Fail::Damaged` with one sentence. S176 asks for the same thing per item: left out of the list, one log line, the file kept.
- **Save Diagnostics (01 S212):** `os_win/src/diagnostics.rs` (the parts list). The only stage 2 part is "the Action Library is not a part". No Action Library folder exists to leave out, so this is a test-only item. Its test should prove that a file in `action library\` is not zipped.
- **Store precedent:** the Device Library store is `core/library/*` (access, disk, naming, record, setups) plus `app/library_store/*` and `app/library_wiring.rs` (975).

### What's missing

1. The store module: list items (Built-in, then Mine, then Imported), read the folder again on focus, add, rename (40 characters), describe, duplicate ("(copy)", "(copy 2)"), delete (file removed), import and export. Works while the profile is running (S175).
2. The `.gflow` format, with a reader, a writer and a format version. Contents per S180-S182 and S184: name, description, Level, boxes with settings and places, numbered connections, open ends, the program version and the format version; no controls, device names, vJoy numbers or mode names except what the boxes name.
3. The flow type: open ends numbered left to right, then top down (S180). Two outside connections into one box give two open ends.
4. Built-in items: read-only, with no file in the folder (S169). Their content is group E.
5. The folder, beside `device library`, moving with it, with no Options › Folders row (01 S124).
6. The Diagnostics test (01 S212).

### Size

Like Stage 1's FLOW (wave 0: 5 program files and 3 test files) plus part of LIBRARY: ~2 writer groups (a core store and format; the app host, folder and move). About 5-7 new files (store, format, flow type, built-in loader, app host), 4-6 changed (`data_folder.rs`, `library/move_to.rs`, `app/library_wiring.rs`, `diagnostics.rs`, `core/lib.rs`, the app install line), 3-4 test files (round trip, unreadable, move-with, Diagnostics).

### Design questions (not decided)

1. **File body.** a) Version 17 XML of the boxes inside a small XML root (the one reader and writer of `core/flow/xml.rs` and `profile_xml`). b) JSON with the boxes as XML strings, as `.gmap` packs hold wires. c) A zip.
2. **Format version.** a) Its own flow format number starting at 1. b) Tied to the profile version (17).
3. **Where built-ins live.** a) Compiled in (`include_str!`). b) Read-only files in the program folder. c) A Qt resource.
4. **Mine or Imported marker.** a) A field in each file. b) Subfolders (S170 says one folder, so b may conflict).
5. **File names.** a) From the item's name (cleaned), renamed on Rename. b) An id-based name, so Rename only changes the file's content.
6. **"Reads the folder again on focus" (S170).** a) A rescan on window focus only, as the spec says. b) A file watcher (adds a moving part).
7. **Who owns S180's open-end numbering.** a) The store's flow type in core (shared by Save and Insert). b) The editor (group C). Fact for the choice: D's insert (S192 connects open end 1) and B's Fits (S167) both read the numbering.

## B. Action Library window and docked panel (stage 2)

The one Action Library window (list, details, the looking-only "How it flows", the item menu), the docked panel's stage 2 parts, and the ways in (Tools › Mapping, Command Palette, window memory).

### Statements

| Page | S | Line | Stage | Gist |
|---|---|---|---|---|
| 01 | S65 | 640 | mixed 1+2 | One command list for menus and palette; Tools › Mapping gains Action Library right after Binding Flow Editor (stage 2 part). |
| 01 | S258 | 875 | stage 2 | Tools › Mapping lists Action Library right after Binding Flow Editor, with no "…". |
| 01 | S262 | 879 | stage 2 | The Action Library window remembers, in the program's settings, the Show and Level choices it was left with (as Search remembers its filters, S171); Fits is not remembere... |
| 13 | S162 | 378 | stage 1 (mentions 2) | tools.bindingFlowEditor and tools.actionLibrary are main-window menu commands; tools.actionLibrary comes with stage 2. |
| 13 | S176 | 392 | mixed 1+2 | The docked panel is declared; filter show?/level? and flowEditor.library.open {row?} are stage 2. |
| 13 | S179 | 395 | stage 2 | The Action Library window is declared. |
| 16 | S143 | 523 | mixed 1+2 | Tools › Mapping: Binding Flow Editor then Action Library (no "…"); the Action Library item must not appear before stage 2. |
| 16 | S144 | 524 | mixed 1+2 | Command Palette finds Binding Flow Editor and Action Library by name and by "flow", "connection", "library" (Action Library part stage 2). |
| 16 | S149 | 532 | stage 1 (mentions 2) | Every way in is a declared action; tools.actionLibrary (stage 2) and *.row.insertItem with an item name (stage 2 drop). |
| 16 | S151 | 539 | stage 2 | The program should have one Action Library window. |
| 16 | S152 | 546 | stage 2 | The window should show a list on the left and the details of the selected item on the right. |
| 16 | S153 | 553 | mixed 1+2 | Find narrows as you type over name and the four detail texts (stage 1 Plain actions; stage 2 flows). |
| 16 | S154 | 560 | stage 2 | The list should have four groups, each a folding heading with its count: Plain actions (n), Built-in flows (n), Mine (n) and Imported (n). |
| 16 | S155 | 567 | stage 2 | The window should remember Show and Level between openings and start with Find empty. |
| 16 | S157 | 580 | mixed 1+2 | Docked panel "Action Library": same items, DME-style side panel, four groups, foot line with "(i): more in the Library" (stage 1: Find, Fits, Plain only). |
| 16 | S158 | 588 | mixed 1+2 | Panel fold/pin/width remembered (stage 1); Find, Show and Level not remembered and start All/Any (Show, Level stage 2). |
| 16 | S161 | 604 | stage 2 | A row in the panel should have an (i) button that opens the Action Library window with that item selected (S151). |
| 16 | S162 | 612 | stage 2 | Selecting a row in the window should show, on the right: the item's name; one line of facts (its origin Built-in, Mine or Imported; Simple or Advanced; what it fits; for ... |
| 16 | S163 | 619 | stage 2 | How it flows should draw the flow's boxes and connections in the Binding Flow Editor's look, for looking only: nothing in it can be moved, selected or connected. |
| 16 | S164 | 627 | stage 2 | The buttons under the details should be Use in Flow Editor, Duplicate to Mine and Export Flow... for a flow, and Use in Flow Editor only for a Plain action. |
| 16 | S166 | 640 | stage 2 | A Plain action's details should show its name, its heading, what it does in one line, the inputs it fits (button, axis, hat) and its connection points, and no How it flow... |
| 16 | S167 | 645 | mixed 1+2 | Fits is worked out: Plain by accepted inputs (stage 1); a flow by what its open ends lead into (stage 2). |
| 16 | S168 | 651 | stage 2 | Simple and Advanced should be a tag on each flow, set by the writer of a built-in and chosen by the user when saving their own. |
| 16 | S171 | 670 | stage 2 | An item of Mine or Imported should have a menu (right-click on its row in the window and in the docked panel, or the Menu key or Shift+F10 on the selected row) holding Us... |
| 16 | S172 | 677 | stage 2 | Rename... should take one line of up to 40 characters (as a configuration's name, 10 S73) and Edit Description... any length. |
| 16 | S173 | 681 | stage 2 | Duplicate to Mine should add a copy to Mine named "<name> (copy)" ("<name> (copy 2)" and so on when that is taken), with the same description, Level and boxes, and select... |
| 16 | S174 | 686 | stage 2 | Delete... should ask first, naming the item, in the program's shared question (01 S140): "This can't be undone." and should then remove the item's file. |
| 16 | S201 | 858 | stage 2 | The buttons should stay as a second way and be reachable without a mouse: the list and the panel move with the arrow keys, Enter uses the row (S189), the Menu key and Shi... |
| 16 | S210 | 913 | mixed 1+2 | Every Library window and panel control and every drag is a declared action; window key actionLibrary; insert takes control, mode and output choices (panel Plain/Find/Fits stage 1). |

Cross-references: S165 (each built-in's four texts) is in E; S189 (Use in Flow Editor) and S190 (refused when it does not fit) are in D; S177 and S185 (Save as Flow and Import in the panel's heading menu) are in C.

Other tagged lines:
- entry-points row 16:171: "Tools > Mapping > Binding Flow Editor (stage 1) and Action Library (stage 2)";
- decision rows 16:1383 (answer 44: "Tools > Mapping > Action Library and the drop on a row come with stage 2") and 16:1460 (question 18: "`show`, `level` and `flowEditor.library.open` come with stage 2");
- gap BF-G28 [2] (16:1165: `WindowDeviceLibrary.qml` is 1269 lines, so the window is its own file);
- 01:1082 ("Stage 2: Tools › Mapping › Action Library, the library window's memory") and 01:1234 (tests: "the Action Library row is absent before stage 2 (S257, S258; fails on today's menu)");
- 01:1466 (question 44 a);
- glossary 289 and 290.

### What exists tonight

- **The panel (stage 1 form):**
  - `ui/flow_editor_window/library_panel.rs` (121). Lines 3-6: "in its stage 1 form ... No (i) button in stage 1 (S161)".
  - `library_json` (55-90) gives one group, "Plain actions (n)". Find matches the name and `what_it_does` (lines 61-69).
  - `doesnt_fit` (104-121) and `tag_of_name` (94-100) name rows by their shown name.
  - State: `LibraryState { find, fits_off }` (18-21). It is used in `ui/flow_editor_window.rs:344`, `:373 library_json`, `:592 library_filter` and `:599` (the Fits toggle).
  - QML: `qml/FlowLibraryPanel.qml` (278). Line 12: "No (i) button and no Open Library before stage 2 (S161)". Line 269 is the foot line without its "(i)" half. The row drag (186-198) is `Drag.Internal`, carrying `flowItem` = the shown name.
- **Declared ids:** `qml/flow_actions.js:311-339` has `flowEditor.library.select`, `library.filter {find?, fits?}` and `flow.insert`. In `action_ids.txt` they are lines 450, 454 and 455. The test pins the stage 2 ids as **not** declared: `test/unit/test_flow_editor_ids.py:61-67` (`STAGE2_IDS` = `connection.fromSetup`, `library.open`, `flow.save`, `flow.import`, `flow.export`).
- **Ways in:**
  - `qml/main_commands.js:141-146` holds `tools.bindingFlowEditor`; its keywords already include "library" (143). `tools.actionLibrary` goes right after it.
  - `qml/MainMenuBar.qml:93` holds the Tools › Mapping item.
  - `qml/MainWindows.qml:366` `openBindingFlowEditor` is the pattern for an `openActionLibrary`.
  - Pins to flip: `test/unit/test_open_ids.py:194-195` (`"tools.actionLibrary" not in commands`) and `test/unit/test_help_show_links.py:337-338`.
- **Details data:** the registry has `name`, `heading`, `inputs`, `points`, `what_it_does`, `form` and `icon` (`core/action_registry.rs:62-90`). That covers S166 (a Plain action's details). It has no "where to use it" or "how to set it up" text for Plain actions. The S153 Find over "the four texts" exists only for flows (E).
- **"How it flows" (S163):** the editor's `chart_json` (`ui/flow_editor_window/chart.rs`, 734) and `qml/FlowCanvas.qml` (601), `FlowBox.qml` and `FlowConnection.qml` draw boxes. None has a read-only mode.
- **Memory:**
  - The panel's fold, pin and width are kept through `ui/device_map/options.rs:52` (`FLOW_PANELS` includes `flow-library`, default width 300 at :522).
  - The window's Show and Level need program settings, like Search's remembered state (`ui/backends/search.rs`; test `search/tests.rs:170`). No key exists.
- **Window pattern:** `qml/ToolWindowMemory.qml`, `qml/SidePanel.qml` (shared with the Device Mapping Editor), and `WindowDeviceLibrary.qml` (1269, pattern only, BF-G28).

### What's missing

1. The window: `qml/WindowActionLibrary.qml` (working name) and its parts. That means the list with four folding groups and counts (S154), the details pane (S162, S166), "How it flows" (S163), the buttons (S164), Find, Show, Level and Fits (S152-S155), and keyboard reach (S201).
2. A backend with no Qt (like `flow_editor_window.rs`) and a thin Qt model. Its rows come from the store (A) plus the registry's Plain actions.
3. The docked panel's stage 2 parts: Built-in, Mine and Imported groups; Show and Level (not remembered, S158); the (i) button and Open Library (S161, `flowEditor.library.open {row?}`); the foot line's "(i): more in the Library" (S157).
4. Item menu for Mine and Imported (S171): Rename… (40 characters, S172), Edit Description…, Duplicate to Mine (S173), Delete… with "This can't be undone." (S174). Built-in items are read-only ("Built-in items are read-only.", 13 S179).
5. Fits for flows (S167): from what open ends lead into (needs A's open ends and `action_registry::accepts`).
6. Ways in: `tools.actionLibrary` in `main_commands.js` and `MainMenuBar.qml`, the palette words (S144), and window memory for Show and Level (01 S262, S155).
7. Declared ids: `actionLibrary.select/filter/useInFlowEditor/duplicateToMine/rename/describe/export/importFlow/delete` (13 S179, 9 ids), `flowEditor.library.open` and the filter's `show?`/`level?` (13 S176), `tools.actionLibrary`. Rows are named by shown name. A name in both Mine and Imported is `bad_args` (16 S210).
8. Help topic `action_library.js` and glossary rows 289-290.

### Size

Like Stage 1's EDBACK (backend with no Qt, 9 program files and a 1044-line test) plus EDFRAME (about 12 QML files) plus part of SHELL. That is ~4 writer groups: backend; window QML; panel stage 2 changes; ways in, ids and Help. About 10-14 new files, 12-15 changed (`library_panel.rs`, `flow_editor_window.rs`, `flow_editor_model.rs`, `FlowLibraryPanel.qml`, `flow_actions.js`, `main_commands.js`, `MainMenuBar.qml`, `MainWindows.qml`, `action_ids.txt`, a settings table, `ui/lib.rs`, the window audit list `test/parity_ui/test_every_window_opens.py:70`), and 6-8 test files (backend rules, QML tests, the flipped pins, ids, window audit).

### Design questions (not decided)

1. **One owner for the list rows.** a) One core or ui module serves both the window and the panel (S157: "the same items"), and `library_panel.rs` becomes a view of it. b) Two backends with a shared row function.
2. **"How it flows" drawing.** a) Reuse `FlowCanvas.qml` and `chart_json` with a read-only flag. b) A small separate drawing component fed by the same chart JSON.
3. **Rename and Edit Description dialogs.** a) The Device Library's naming dialog pattern (10 S73). b) New small dialogs.
4. **Show and Level memory.** a) New program-settings keys (an addition; reported). b) `ToolWindowMemory` window state.
5. **Plain action texts for Find.** a) Plain actions match their name and `what_it_does` only, as today. b) Add "where to use it" and "how to set it up" to the registry (S153 says the four texts for items that have them; UNSURE whether Plain actions need all four).

## C. Making flows: Save as Flow, Import, Export (stage 2)

Turning selected boxes into a flow in Mine, and moving flows in and out as `.gflow` files.

### Statements

| Page | S | Line | Stage | Gist |
|---|---|---|---|---|
| 01 | S66 | 641 | stage 1 (mentions 2) | Nothing greyed; before stage 2, Save as Flow… and Insert › Flow… are not shown at all (they appear with stage 2). |
| 13 | S178 | 394 | stage 2 | Saving, importing and exporting flows from the editor are declared. |
| 16 | S58 | 350 | stage 1 (mentions 2) | Editor File menu: Save as Flow… from stage 2 (greyed unless boxes are selected), Close; Import Flow… is not in it. |
| 16 | S177 | 704 | stage 2 | Save as Flow... should be on the chart's right-click menu when boxes are selected, in the editor's File menu with the same rule (S58), and in the docked panel's heading m... |
| 16 | S178 | 710 | stage 2 | Save as Flow... should open a box titled Save as Flow with Name (one line up to 40 characters, required), Description (any length; it becomes the flow's What it does), Le... |
| 16 | S179 | 717 | stage 2 | Save as Flow should change nothing in the profile: no Undo step, no History entry, and the profile should not be marked as changed. |
| 16 | S181 | 728 | stage 2 | A connection that leaves the selection to a box that isn't selected should not be kept in the flow. |
| 16 | S183 | 740 | stage 2 | Saving a flow with the name of one already in Mine should ask "A flow called <name> is already in Mine." with Replace, Keep Both and Cancel. |
| 16 | S184 | 746 | stage 2 | Export Flow... should write one flow to a file the user names, '<name>.gflow', in the Windows Save box starting in the last folder used. |
| 16 | S185 | 753 | stage 2 | Import Flow... (the button at the top right of the Action Library window and the panel's menu) should open the Windows Open box for '.gflow' files, read each chosen file ... |
| 16 | S186 | 759 | stage 2 | A '.gflow' file that can't be imported (not a flow file, damaged, a newer format than this program reads, or one naming an action this program doesn't have) should add no... |
| 16 | S187 | 765 | stage 2 | Dropping '.gflow' files from File Explorer onto the Action Library window or its docked panel should import them as S185 and S186 say. |
| 16 | S205 | 879 | stage 2 | Selected boxes dropped onto Mine (the panel's Mine heading or the window's Mine) should open Save as Flow (S178) with Name filled with the first selected box's name; the ... |
| 16 | S206 | 884 | stage 2 | A '.gflow' file from File Explorer dropped onto the window or the panel should import it (S187). |

Cross-references: S180-S182 (what a flow holds) are in A; S205 (selected boxes dropped on Mine) and S206 and S187 (a `.gflow` dropped from Explorer) are here because they run Save as Flow and Import; S173 (Duplicate to Mine) is in B.

Other tagged lines:
- entry-points row 16:181 ("Save as Flow... (selected boxes); Import Flow...; Export Flow... ... (stage 2)");
- glossary 285 and 288 (flow, open end);
- picture `10-flow-editor-save-flow.png`.

### What exists tonight

- **Selection:** `ui/flow_editor_window.rs:71` (`Selection`), `:325 selection_json` and `:330 selection()`. The editor knows the selected boxes and connections.
- **Graph walks to find outside connections:** `core/flow/graph.rs:176 ins`, `:166 outs`, `:192 reach`.
- **Places:** saved places come from `core/flow.rs` (`place_of`) and laid-out places from `core/flow_layout.rs:167 lay_out` (`Laid::saved_place`). S180 numbers open ends by chart position, so it needs whichever place is drawn.
- **Menus:** `qml/FlowMenuBar.qml:8` says "Stage 2 rows (Save as Flow…, Insert › Flow…) are not shown (01 S66)". The File menu is at `:34`. The test pins that they are absent: `test/unit/test_flow_editor_ids.py:180-183` (`"Save as Flow" not in src`).
- **File dialogs and drops:** `qml/WindowDeviceLibrary.qml:1146-1170` (FileDialog with `nameFilters`, `defaultSuffix`) and `:1172-1185` (DropArea taking `.gmap` URLs from Explorer).
- **Duplicate-name question:** the shared question pattern is 01 S140 (`askRemove` and the program's question box). No "Replace / Keep Both / Cancel" question exists for the library.
- **Run Command and Load Profile links (S182):** `qml/FileLinks.qml:95` ("Linked" / "Not linked") and Device Pack import facts `core/device_pack/facts.rs:282 link`.

### What's missing

1. The cut, selection to flow (core): the boxes with settings and places, the inside connections with their numbers, one open end per outside connection, the numbering (S180), and the paths of Run Command and Load Profile only (S182).
2. The Save as Flow box (S178): Name (40 characters, required), Description, Level, and the open-end note ("n open end(s): ...", S181). It makes no Undo step, no History entry and no change mark (S179).
3. Name clash (S183): "A flow called <name> is already in Mine." with Replace, Keep Both and Cancel.
4. Export Flow… (S184): Windows Save box, last folder used, works on built-ins.
5. Import Flow… (S185, S186): Windows Open box, several files, bad files refused with the reason; also the Explorer drop on the window and the panel (S187, S206).
6. Drag of selected boxes onto Mine (S205) opens Save as Flow with the name filled.
7. Ids: `flowEditor.flow.save {name, description, level?}`, `flowEditor.flow.import`, `flowEditor.flow.export` (13 S178), and `actionLibrary.importFlow {path}` and `actionLibrary.export {row, path}` (13 S179, shared with B). The test's `STAGE2_IDS` moves to "declared".
8. Menu rows: File › Save as Flow… (greyed unless boxes are selected, 16 S58; 01 S66), the chart's right-click menu, and the panel heading's menu.

### Size

Like a Stage 1 wave 1 core group (the cut is pure and tested without Qt, like LAYOUT: 5 files including a 595-line test) plus a small EDFRAME-style UI slice: ~2 writer groups. About 4-6 new files (cut module, Save as Flow box QML, name-clash question, import/export host), 5-7 changed (`flow_editor_window.rs`, `flow_editor_model.rs`, `FlowMenuBar.qml`, `FlowCanvasMenu.qml`, `FlowLibraryPanel.qml`, `flow_actions.js`, `action_ids.txt`), and 3-4 test files.

### Design questions (not decided)

1. **Open-end order by place.** a) Use the drawn places (saved, or laid out by `flow_layout` when unsaved). b) Saved places only, with unsaved boxes ordered by the layout's order.
2. **Mine's order.** S183 says Replace keeps "its place in Mine's order", but no statement says what that order is. a) An order list kept in the folder (a second file beside the `.gflow` files). b) Order by name. c) Order by save time, taken from the file. (UNSURE: the spec has no answer; the user may need to be asked.)
3. **The selection's controls and gates.** S177 says controls and the drawn gates are never part of a flow, and S180 says a connection from a control becomes an open end. a) Leave the selected controls and gates out silently. b) Name them in the Save as Flow note box. (Only the note's words are open.)
4. **Where Import and Export run.** a) A core module (A's store) called by both windows. b) Each window calls the store's file functions directly.

## D. Inserting a flow or an item, and the drags (stage 2)

Putting a flow or Plain action into the profile from every way in: the copy with new ids, open end 1, the Before box from the same plan as Copy and Restore, one Undo step, History at the next Save, OSC and red outputs. Also every drag and drop that inserts or connects.

### Statements

| Page | S | Line | Stage | Gist |
|---|---|---|---|---|
| 01 | S273 | 890 | stage 2 | After a flow is inserted with an item left "as it is, shown red" (16 S195), each red output is a Binding output not found line in Health like any other, and counts as one... |
| 08 | S150 | 281 | stage 2 | An insert reaches History at the next Save. |
| 08 | S64 | 353 | stage 1 (mentions 2) | Device Pack import warning and its plan (stage 1); the same plan serves inserting a flow at stage 2 (08 S149). |
| 08 | S149 | 373 | stage 2 | The plan also answers for inserting a flow. |
| 09 | S200 | 615 | stage 2 | Inserting a flow that names OSC inputs or targets. |
| 10 | S69 | 251 | stage 2 | Copy to Another Stick, Restore to This Stick and inserting a flow or an Action Library item into the Binding Flow Editor (16 S194) should warn and ask like an import does... |
| 10 | S83 | 265 | stage 2 | Inserting a flow or an Action Library item should open the Before box (S69) only when the item needs a choice: a vJoy device this PC lacks, a mode the flow tests that the... |
| 13 | S125 | 341 | stage 2 | Shortcuts and drags: each drag runs the same declared action as its button, with the drop target as arguments. |
| 13 | S164 | 380 | mixed 1+2 | Row Insert is one action per page ({row, item}); at stage 2 item may be an Action Library item's shown name (the drop on a row). |
| 13 | S172 | 388 | mixed 1+2 | Editing connections is declared; flowEditor.connection.fromSetup {device, control, target} (Setup control onto an open end) is stage 2. |
| 13 | S180 | 396 | stage 2 | Each drag is the same action as its button. |
| 16 | S60 | 354 | stage 1 (mentions 2) | Editor Insert menu: Action… (stage 1) and, from stage 2, Flow… (the library's list). |
| 16 | S126 | 503 | stage 1 (mentions 2) | Pages edit boxes only by Insert, Delete actions… and (stage 2) the drop of a library item on a row. |
| 16 | S145 | 525 | stage 2 | Dropping an item from the Action Library onto a control row should open the Binding Flow Editor at that control and insert the item there, connected to the control, in th... |
| 16 | S146 | 526 | stage 2 | A row that the item doesn't fit (an axis item on a button row, by the item's Fits, 16 S167) should not take the drop and should show the no-drop cursor. |
| 16 | S188 | 770 | stage 2 | A flow should not stay linked to its source. |
| 16 | S189 | 777 | mixed 1+2 | Use in Flow Editor (button, menu, Enter in panel, double-click in window) opens the editor and inserts (panel Enter on Plain is stage 1; window stage 2). |
| 16 | S190 | 784 | mixed 1+2 | An item that does not fit is refused with "<name> doesn't fit <control>: it takes ..." (Plain stage 1; flows stage 2). |
| 16 | S191 | 789 | stage 2 | Inserting a flow should add copies of its boxes with new ids to the profile, in the lane of the mode where it is dropped. |
| 16 | S192 | 796 | stage 2 | Dropped onto a control's box, or inserted with Use in Flow Editor while one control is shown, the flow's open end number 1 should get a connection from that control's fir... |
| 16 | S193 | 802 | stage 2 | An open end that nobody connects should stay on the chart, be saved in the profile like any other box's connections, show the editor's "nothing reaches this box" hint (16... |
| 16 | S194 | 807 | stage 2 | Inserting a flow should open the box Before you insert "<name>" only when the flow needs a choice from the user: an output it sends to a vJoy device this PC doesn't have;... |
| 16 | S195 | 816 | stage 2 | The box should say, for an output this PC doesn't have, "vJoy 4 isn't on this PC, and 1 action sends to it." with Send them to (this PC's vJoys, those the profile doesn't... |
| 16 | S196 | 824 | stage 2 | For a mode the flow tests that the profile doesn't have, the box should say "It tests the mode Landing, which this profile doesn't have." with a checkbox Create the mode ... |
| 16 | S197 | 830 | stage 2 | The box should always end with the line "Inserting only adds: copies of the flow's n boxes, connected to <control> where you dropped it. |
| 16 | S198 | 839 | stage 2 | One insert should be one named step in the profile's one Undo list: "Insert <name>". |
| 16 | S199 | 844 | mixed 1+2 | Insert and any drop that would insert are refused while the profile is running; rows greyed, no drag (panel Plain stage 1; rest stage 2). |
| 16 | S200 | 852 | mixed 1+2 | The editor accepts the drags of S202-S207, each the same as its button, with a drop highlight (Plain stage 1; rest stage 2). |
| 16 | S202 | 865 | mixed 1+2 | A library row dropped on empty chart inserts it there, unconnected (Plain stage 1; flow stage 2). |
| 16 | S203 | 870 | mixed 1+2 | A library row dropped on a control's box inserts and connects it, through the Before box when needed (Plain stage 1; flow stage 2). |
| 16 | S204 | 875 | stage 2 | A control dragged from the Setup tree onto an open end should make the connection; a control that doesn't fit the box the open end leads into is refused as S190 says. |
| 16 | S207 | 888 | stage 2 | A library row dropped onto a control's row on a binding page should open the Binding Flow Editor at that control with the item inserted and connected, through the same Be... |

Cross-references: S205, S206 and S187 (drops that save or import) are in C; S201 (keyboard reach of the list and panel) is in B; hint 4 on an unconnected open end (S193) is checked by G.

Other tagged lines:
- entry-points rows 16:174 ("A library item dropped on a binding row (stage 2)") and 16:181;
- decision rows 16:1329 (J a: "drop a library item on a row (stage 2)") and 16:1450 (question 8: "`flowEditor.connection.fromSetup` comes with stage 2");
- gap **BF-PLAN-FLOW** (08:584: "open, stage 2; S64, S132, S149: the plan answers for a pack and a Library Copy today, not for a flow; it must also open the question only when a choice is needed (question 51)") and 08:588 ("BF-PLAN-FLOW stays open (stage 2)");
- 10:385 ("the Insert side of S69 and the window side (S83, S84, S86) stay stage 2");
- 10:91 ("`qml/LibraryBefore.qml` (S69) becomes the one Before box for Copy, Restore and Insert a flow, with the insert title (stage 2)");
- 01:1082 ("the red items after an insert");
- gap BF-W2-13 (16:1221: the library row's `Drag.Internal` drag has never run in a built program);
- glossary 265 (the Before box);
- picture `09-flow-editor-insert-flow.png`.

### What exists tonight

- **Insert of one Plain action:**
  - `ui/flow_editor_window/edits.rs:525 insert_item(name, x, y, onto)` makes one step labelled "Insert <name>" and is refused while running (16 S199: `Refusal::running()`, :529-532).
  - It uses `:374 target`, `:470 make_box` and `:542 check_insert` (the drop highlight, pure).
  - Qt invokable: `ui/flow_editor_model.rs:182`. Declared as `flowEditor.flow.insert {item, x?, y?, onto?}` (`qml/flow_actions.js:330-339`, `action_ids.txt:450`).
- **Model operations a multi-box insert can be built from:** `core/profile_model/flow_edit.rs:181 add_box`, `:202 add_box_after`, `:295 duplicate_box`, `:341 connect`, `:362 check_connection` (the loop rule), `:44 add_start` (a binding where none exists); id remap `core/flow/xml.rs:213 remap_ids`; layout for unplaced boxes `core/flow_layout.rs:167 lay_out`.
- **One Undo step:** `core/profile_model/undo_record.rs:658 record_step(place, kind, label, f)`. An inner `record_step` makes no step of its own (16 S89), so one insert of many boxes can be one step. Mode creation inside that step is UNSURE: Manage Modes keeps its own Undo scope (16:38), and `ModelChange` was not checked for added modes.
- **Plans:**
  - `core/device_pack/plan.rs:33 Plan` has `missing_logical`, `missing_osc`, `other_devices`, `wrong_modes` (:49, Change Mode targets), `osc_targets` and `lost_osc_targets`. It is built by `core/device_pack/wires.rs:29 plan_wires(loaded, chosen, limits)` from a **loaded pack** (wires per mode).
  - The Library copy plan is `core/library_copy/plan.rs:352 plan_copy` (a configuration).
  - Neither takes a flow's boxes, which is gap BF-PLAN-FLOW.
  - 08 S149 says a missing Change Mode target is **not** a reason for a flow, while `wrong_modes` exists for packs.
  - The registry's `modes` hook (`core/action_registry.rs:90`) gives the modes a box names (the Condition's mode test).
- **The Before box:** `qml/LibraryBefore.qml` (215; `title` :23, `plan` :25; used as "Before you copy" in `qml/LibraryPageCopy.qml:376` and "Before you make it active" in `LibraryPageActive.qml:199`). There is no insert title and no "Inserting only adds ..." line (S197).
- **Red outputs after an insert (S195, 01 S273):** the chart already marks a box whose output can't be sent: `ui/flow_editor_window/chart.rs:655-660` (`health::declared` → `mark {kind: "error"}`), drawn by `qml/FlowBox.qml:134-140`. Health's "not found" rule is `core/health.rs:893-908`. 01 S273 is likely test-only (UNSURE).
- **History (08 S150):** `core/history_profile.rs:426 record_save`, `app/profile_host.rs:364 record_save`. The per-input entries already follow connections (HISTORY, stage 1). S150 is likely test-only (UNSURE).
- **Drops:**
  - The canvas drop is `qml/FlowCanvas.qml:574-576` (keys `dragKey`; it reads `flowItem` at :273), fed by the panel row drag (`qml/FlowLibraryPanel.qml:186-198`, `Drag.Internal`).
  - The pages' rows have a DropArea for their own row drag only: `qml/ControlTree.qml:1125-1132` (`keys: [_tree.dragMime]`, :1186).
  - Page insert by kind: `ui/binding_pages/control_layout/flow_calls.rs:58-62 insert_item(row, tag)` and `ui/backends/layout_profile/edits.rs:98`. They take an action **kind**, not a library item.
  - Setup tree drag: `qml/FlowSetupPanel.qml` (228) has no drag onto an open end. `flowEditor.connection.fromSetup` is not declared (`test_flow_editor_ids.py:61-67`).
- **OSC (09 S200):** the plan's `missing_osc`, `osc_targets` and `osc_target_moves` exist for packs (`plan.rs:41-56`).
- **Links (16 S182, insert side):** `qml/FileLinks.qml:95` and `core/device_pack/facts.rs:282`.

### What's missing

1. **Core insert:** copy a flow's boxes with new ids into the profile, in the lane of the mode where it was dropped (S191). Keep relative places, with the top left where it was dropped. Lay out unplaced boxes. Keep connection numbers. Connect open end 1 from the control's first binding, making one when none exists (S192). Leave other open ends open (S193). Replace nothing.
2. **The plan for a flow (BF-PLAN-FLOW):** built from the flow's boxes only. It shows the S64, S132, S137 and S139 lines that apply. It opens only when a choice is needed (S194): a vJoy this PC lacks; a mode tested that the profile lacks; an output already used; a missing Logical Device or OSC input or target. A missing Change Mode target is not a reason.
3. **The Before box's insert form:** the title `Before you insert "<name>"`; Send them to (S195); Create the mode (S196, under Default); the closing line (S197); the "leave as it is, shown red" choice.
4. **Undo:** one step "Insert <name>" that also takes back the modes made and the vJoy choices (S198).
5. **Use in Flow Editor from the window (S189).** Refusals: does not fit (S190); while running (S199).
6. **Drags:**
   - library row onto a page row: opens the editor at that control and inserts (S145, S146, S207, 13 S164 with `item` = a shown name);
   - Setup control onto an open end (S204, `flowEditor.connection.fromSetup {device, control, target}`, 13 S172);
   - every drop is the same declared action (S200, 13 S125, S180).
7. **Insert › Flow…** in the editor's Insert menu (16 S60, 01 S66).
8. **Tests for the links (S182):** inserted Run Command and Load Profile boxes show Link… and "Not linked".

### Size

Like Stage 1's PACK (about 14 files across `device_zip`, `device_pack`, stores) for the plan, plus an EDBACK edits slice and ROWS-RUST, ROWS-QML and ROWS-BRIDGE slices for the page drop. That is ~4 writer groups: core insert and flow plan; editor insert, Before box and menu; page-row drop and API; Setup-to-open-end drag. About 6-8 new files, 15-20 changed (`device_pack/plan.rs` or a sibling, `LibraryBefore.qml`, `edits.rs`, `flow_editor_model.rs`, `FlowCanvas.qml`, `FlowSetupPanel.qml`, `FlowMenuBar.qml`, `ControlTree.qml`, `flow_calls.rs`, `layout_profile/edits.rs`, the page models, `flow_actions.js`, `action_ids.txt`, the app shell's insert call), and 6-8 test files (core insert, plan for a flow, Undo with modes, History at next Save, OSC lines, drop pins, E2E).

### Design questions (not decided)

1. **Plan entry for a flow.** a) A new `plan_flow(boxes, profile)` that reuses the Plan's line builders, splitting `plan.rs` and `wires.rs` into shared parts first (pure move). b) Turn the flow into a pack-shaped `Loaded` and call `plan_wires`, then filter out `wrong_modes`. c) A new plan type with its own lines.
2. **Modes made by the Before box inside the insert's Undo step.** a) Extend the model's captured change (`ModelChange`) to hold modes added. b) Make the mode through the model inside `record_step` and test that Undo removes it. c) A two-part step like `record_step_with_page`.
3. **Drag across windows.** The window's rows are in another top-level window from the editor and the main window, and `Drag.Internal` (today's panel drag) does not cross windows (BF-W2-13 is unproven even inside one window). a) `Drag.Automatic` with a private MIME type. b) Only the docked panel drags; the window offers buttons (this conflicts with S207's row drop from "the window").
4. **The row drop on a page.** a) `*.row.insertItem {row, item}` with a shown name opens the editor and inserts (13 S164). b) The page asks the editor through `MainWindows.openBindingFlowEditor` and the editor inserts. (13 S164 says one id per page; what opens the editor is open.)
5. **Insert onto "everything" view.** S191 says "the lane of the mode where it is dropped". a) The lane under the drop point. b) The status bar's mode. (UNSURE whether every drop point has a lane.)

## E. Starter set: the nine built-in flows (stage 2)

The content that ships read-only in Built-in: nine flows, each with Level, Fits, one open end and four texts, and each proven to do what its name says.

### Statements

| Page | S | Line | Stage | Gist |
|---|---|---|---|---|
| 16 | S165 | 633 | stage 2 | Each built-in flow should come with its own written explanation in the program's words: What it does, Where to use it, How it flows (the numbered notes of S163: what to c... |
| 16 | S208 | 895 | stage 2 | The program should ship these nine built-in flows, in this order, with these tags: Toggle on press (Simple, fits a button), Short / long press (Simple, button), Double ta... |
| 16 | S209 | 904 | stage 2 | Each starter flow should be made only of actions the program already has (and Wait), have one open end for the user's control and all four texts of S165, and do what its ... |

Cross-references: S169 (Built-in is read-only, with no file) is in A; S162-S164 (how the window shows them) and S168 (the Simple and Advanced tag) are in B.

Other tagged lines:
- gap **BF-G39** [2] (16:1176): "the lead drafts each from existing actions and the user sees a picture of each before it is built (answer 43)";
- design section 10 lists the ten starter flows (`claude/plans/2026-12-23-binding-flow.md:437-439`);
- picture `11-action-library-window.png` ("Hold to repeat a key": Map to Keyboard F5, then Wait 200 ms while held, back to the key).

### What exists tonight

- No built-in flow, no text and no loader.
- **The kinds they may use:** the registry's 27 declarations (`test/golden_files/action_registry.json`; `core/action_registry.rs`), Wait included (`actions/src/wait.rs`, 474; its Hold, Count and Toggle repeat).
- **Engine tests to copy for behaviour:** `core/wiring/tests/loops.rs`, `core/wiring/path_record/tests/wait_rounds.rs` (127), and the `actions/src/testkit.rs` builders (`root`, `holder`, `profile`, `connects`).

### What's missing

1. The nine flows in the A format, in the S208 order and tags: Toggle on press; Short / long press; Double tap for a second button; Hold to repeat a key; Mode shift; Cycle through modes; Axis curve (gentle center); Throttle detents; Two-stage trigger. "Axis with a precision button" is left out.
2. Four texts each (S165), in the program's words (glossary).
3. A picture of each for the user **before** they are built (BF-G39, answer 43). That is a lead and user step, not code.
4. Tests:
   - each loads;
   - its Fits and Level match S208;
   - it uses only registered kinds;
   - it has one open end;
   - inserted on a fitting control with the profile running, it does what "What it does" says;
   - its outputs name vJoy 1 (S209).

### Size

Smaller than any Stage 1 group in code, but it has a user step. ~1 writer group (Sonnet-sized, like HELP in wave 0: 5 files plus a test), after the lead's drafts and the user's look. About 9-11 data files (one per flow, plus perhaps a text table), 1-2 code files (the built-in list), and 1-2 test files (~10-20 tests).

### Design questions (not decided)

1. **Who drafts.** a) The lead drafts all nine, as BF-G39 says. b) A helper drafts and the lead checks before the pictures.
2. **Whether every flow can be made from existing kinds.** UNSURE for "Throttle detents" and "Two-stage trigger" with no new kind; it needs a check per flow before the pictures. a) Build only what existing kinds can do, and ask the user about any that can't. b) Ask the user first.
3. **Mode names in Mode shift and Cycle through modes** (S184: no mode names except those a Condition tests). a) Placeholder modes the Before box offers to create (S196). b) Flows that test "current mode is ..." of a named mode.
4. **Where the texts live.** a) Inside each built-in file. b) A Rust table beside the list.

## F. Preview (stage 3)

The real engine run on the open profile while it is stopped, with nothing leaving the program. It covers starting and stopping, working controls by hand, its own mode and pause, the lit path, the would-send list, and rebuilding on each edit. The table tags each statement **[core]** (engine, app host) or **[ui]** (editor window), as a possible split into two waves or two sub-contracts.

### Statements

| Page | S | Line | Stage | Gist |
|---|---|---|---|---|
| 06 | S201 | 368 | stage 1 (mentions 3) [ui] | Each run has its own observers (stage 1); Preview itself is stage 3 (06 S204-S206). |
| 06 | S204 | 371 | stage 3 [core] | Starting the profile ends Preview first. |
| 06 | S205 | 372 | stage 3 [core] | Preview runs off the window's thread. |
| 06 | S206 | 373 | stage 3 [core] | A Map to Logical Device in Preview. |
| 09 | S199 | 614 | stage 3 [core] | Preview sends nothing by OSC. Nothing Preview does leaves the program as an OSC message: a Send OSC box is only listed as "would send", nothing appears in the OSC Monitor... |
| 13 | S181 | 397 | stage 3 [ui] | Preview is declared. 'flowEditor.preview.start' and 'flowEditor.preview.stop' (View › Preview, a checkable item, runs the one its state calls for; the word Preview at the... |
| 13 | S183 | 399 | stage 3 [core] | Starting the profile while Preview is on stops Preview first. |
| 16 | S211 | 929 | stage 3 [ui] | View › Preview in the Flow Editor should be a checkable item: selecting it starts Preview and clearing it stops Preview. |
| 16 | S212 | 930 | stage 3 [ui] | The right end of the Flow Editor's menu bar, which shows Running or Stopped (16 S57), should also show the word Preview after it ("Stopped · Preview"). |
| 16 | S213 | 931 | stage 3 [ui] | While the profile is running, View › Preview and the word Preview should be greyed with the reason "The profile is running." (the one running note of 04 S49), and the Flo... |
| 16 | S214 | 932 | stage 3 [ui] | Preview should be on only while the Flow Editor is open: closing the Flow Editor stops Preview. |
| 16 | S215 | 933 | stage 3 [core] | Stopping Preview (Stop Preview, clearing View › Preview, closing the Flow Editor, or starting the profile) should let go of every control Preview holds, end every Wait lo... |
| 16 | S216 | 934 | stage 3 [core] | Starting the profile while Preview is on should stop Preview first, as S215 says, and then start the profile. |
| 16 | S217 | 938 | stage 3 [ui] | While Preview is on, a bar across the top of the canvas should read "Preview: nothing is sent to vJoy, keys, sounds or programs." and hold the Mode drop-down, Release all... |
| 16 | S218 | 939 | stage 3 [ui] | While Preview is on, the Flow Editor's status bar should show "Preview · Mode <name>" and "Last: <what Preview would have sent last>" (for example "Last: Key F5 (Wait, ro... |
| 16 | S219 | 943 | stage 3 [core] | For the same presses, Preview should give the same sends, in the same order and at the same times, as the Run: the same actions, one memory for each box, and the same Tem... |
| 16 | S220 | 944 | stage 3 [core] | Preview should be built from the open profile the way the Run is built, so it leaves out what the Run leaves out: an unfinished box, and the boxes of a loop that has no W... |
| 16 | S221 | 945 | stage 3 [ui] | When the open profile can't be built for Preview at all, the Flow Editor's status bar should say what happened, why and what to do (the form of the writing guide), and Pr... |
| 16 | S222 | 946 | stage 3 [core] | Preview should need neither the controllers nor the output devices: a binding on a controller that isn't plugged in is worked by hand like any other (03 S150), and a Map ... |
| 16 | S223 | 947 | stage 3 [core] | Preview should keep its own state apart from the program's: starting, using and stopping Preview should leave the program's current mode, its pause, the input state the S... |
| 16 | S224 | 948 | stage 3 [core] | Preview should start in the mode a Run of the profile would start in (the Startup Mode, 04 S52). |
| 16 | S225 | 949 | stage 3 [core] | Preview should start with no control held, nothing remembered, and every Toggled on state off. |
| 16 | S226 | 953 | stage 3 [ui] | With Preview on, clicking the control box of a button, a key or a hat direction should press that control, and clicking it again should release it; a "held" line under th... |
| 16 | S227 | 954 | stage 3 [ui] | With Preview on, the control box of an axis should show a small slider: moving the slider sets the axis, and the value rides along the lit connections. |
| 16 | S228 | 955 | stage 3 [ui] | Preview should let you set, by hand, the state of any control a Condition tests (Toggled on or Pressed, 05 S161), whether or not that control has a connection to anything... |
| 16 | S229 | 956 | stage 3 [ui] | With Preview on, double-clicking a control in the Setup tree should press that control in Preview (and release it on the next double-click), in addition to selecting it a... |
| 16 | S230 | 957 | stage 3 [ui] | The Mode drop-down in the Preview bar should list the profile's modes and set Preview's own mode. |
| 16 | S231 | 958 | stage 3 [core] | A Condition's "current mode is ..." test should, in Preview, read Preview's mode and never the program's current mode (16 S42). |
| 16 | S232 | 959 | stage 3 [ui] | The mode lanes and the paths a mode inherits should follow Preview's mode: the lane for Preview's mode says "active in Preview" and the lane for another mode says "not ac... |
| 16 | S233 | 960 | stage 3 [ui] | Release all should let go of every control Preview holds by hand, and the releases that follow should show in the would-send list. |
| 16 | S234 | 961 | stage 3 [core] | Release all should end a Wait loop set to Hold and leave a Wait loop set to Count or Toggle going until Stop Preview, because a release ends only a Hold loop in a Run (16... |
| 16 | S235 | 962 | stage 3 [core] | Change Mode inside Preview should change Preview's mode only and leave the program's current mode as it was; a Change Mode to a mode the profile lacks is ignored, as in a... |
| 16 | S236 | 963 | stage 3 [core] | Pause and Resume inside Preview should pause and resume Preview only and leave the program's pause as it was; while Preview is paused it should follow the Run's pause rul... |
| 16 | S237 | 964 | stage 3 [core] | A Wait loop should go on in Preview as it does in a Run, for its repeat setting (Hold, Count or Toggle), and a mode change should not end it (16 S36). |
| 16 | S238 | 965 | stage 3 [core] | A Map to Logical Device in Preview should drive that control's own bindings inside Preview as the Run does, the 8-hop limit included (06 S94, S94a), and should be listed ... |
| 16 | S239 | 969 | stage 3 [ui] | Preview should light the path each press takes with the same lights as the live view (16 S107): the lit connections, the box where the path stopped with its reason, the v... |
| 16 | S240 | 970 | stage 3 [ui] | A Wait box that is lit in Preview should show which round it is on, for example "round 3", and a Wait loop should give one reason record for each round (06 S196). |
| 16 | S241 | 971 | stage 3 [ui] | An axis moved by hand in Preview should light the path at most as often as Trace's axis rate (01 S148) and should always end on its last value (16 S110). |
| 16 | S242 | 972 | stage 3 [ui] | Under the canvas, the Flow Editor should show a list headed "WOULD SEND (nothing was sent)" while Preview is on, newest line first. |
| 16 | S243 | 973 | stage 3 [ui] | Each line of the would-send list should show the time to the millisecond, what would have been sent ("vJoy 1 Button 7 = on", "Key F5 press") and where it came from ("Butt... |
| 16 | S244 | 974 | stage 3 [ui] | The would-send list should cover every output: vJoy, keyboard, mouse, Xbox, Logical Device, Send OSC, Play Sound, Text to Speech, Run Command and Load Profile. |
| 16 | S245 | 975 | stage 3 [ui] | Send OSC, Play Sound, Text to Speech, Run Command and Load Profile should only be listed in Preview, worded as "would ..." (for example "would play ..."), and Load Profil... |
| 16 | S246 | 976 | stage 3 [ui] | An output this PC can't send to (a vJoy it doesn't have) should show, in the would-send list and on its box, in red as "would send here · vJoy 4 isn't on this PC". |
| 16 | S247 | 977 | stage 3 [ui] | The would-send panel should end with a line Not in Preview that names each script binding (its control and mode) and each box Preview leaves out (S220) with the reason, a... |
| 16 | S248 | 978 | stage 3 [ui] | The would-send list should be cleared when Preview stops and when the Flow Editor closes. |
| 16 | S249 | 982 | stage 3 [core] | Nothing Preview does should reach a real output: no vJoy button or axis, key, mouse move, Xbox button, sound, speech, OSC message, program or profile change should leave ... |
| 16 | S250 | 983 | stage 3 [core] | Presses made in Preview should not be counted by the binding counters (06 S197), recorded by Session Record, shown in Trace's Path row (06 S196), counted in the figure 'p... |
| 16 | S251 | 984 | stage 3 [core] | A press made in Preview should not change what OSC Feedback or a Home card shows for an action's state (09 S157, S158), and a macro that plays in Preview should not hold ... |
| 16 | S252 | 988 | stage 3 [ui] | While Preview is on the profile is stopped, so the Flow Editor and the Action Library should stay editable (04 S49 does not apply). |
| 16 | S253 | 989 | stage 3 [core] | Each edit should rebuild Preview: the held controls are let go, the Wait loops and timers end and the memory is forgotten as S215 says, and Preview stays on with its mode... |
| 16 | S254 | 990 | stage 3 [ui] | An edit should leave the lines already in the would-send list as they are. |
| 16 | S255 | 991 | stage 3 [core] | Preview should not change the profile: its held controls, hand-set states, mode and would-send list should not be saved in the profile, should not be in History and shoul... |
| 16 | S256 | 995 | stage 3 [ui] | Each Preview gesture should be a declared control-API action (13 S119, S120, S125, S127): 'flowEditor.preview.start' and 'flowEditor.preview.stop' (View › Preview, the wo... |

Other tagged lines:
- entry-points row 16:180 ("View > Preview (checkable) ... Release all; Stop Preview (stage 3)");
- 06:205 ("Preview's engine entry (`Wiring::build` with recording outputs, stage 3, page 16)");
- gaps **BF-G23** [3] (16:1160: a build-only wiring), **BF-G24** [3] (16:1161: global state `action_state` `REGISTRY` and macro `PLAYING`, "UNPROVEN") and **BF-G25** [3] (16:1162: `output.rs` is 1472 lines);
- the owns row 16:141;
- the threads notes 16:229-230;
- glossary 101 and 291;
- picture `06-flow-editor-preview.png`.

### What exists tonight

- **Own observers per wiring (06 S201, built in stage 1):**
  - `core/wiring/runtime.rs:42-55` (`ObserverSet::{Run, Own}`), `:166 build_with_observers`;
  - `core/wiring/observe.rs:8-11` ("a wiring built with a list of its own (a test, Preview in stage 3) reports only to that list, so its presses are never traced, counted or recorded").
  - Session Record listens on the program list (`app/src/session_record.rs:153 observers().add`), so an `Own` list keeps Preview's presses out of it (S250).
- **Fakes for every output:** `core/output.rs:1011 Outputs::recording`, `:1045 recording_with_host`, `:600 HostRecorder` (sounds, speech, OSC, commands into one ordered log). `output.rs` is 1472 lines (BF-G25: new code goes beside it).
- **Hand-driven input state:** `core/wiring/state.rs:82 InputStateTable`; `runtime.rs:488 set_input_state`, `:511 run_due_timers` ("call on the input thread"), `:582 process_event`, `:359 stop`.
- **Per-wiring mode, pause and Load Profile:** `core/wiring/dispatch.rs:130-152`. Pause, Resume and ToggleActive set the wiring's own `active`. `Request::LoadProfile` is only kept for the app (`actions.rs:228-231`: "The wiring only keeps it for the app"). The Condition's mode test reads the wiring's mode (`actions/src/condition.rs:499 test.holds(reads.mode)`). That fits S231, S235 and S236, if Preview's wiring is never handed to the app's loader.
- **What the Run leaves out (S220, S247):** `core/wiring/graph/build.rs:52 left_out` and `:158-160 LeftOutWhy::Unfinished`; `core/wiring/factory.rs:289` (`Ok(None)` for an unfinished box). BF-G23 says a builder **error** still fails the whole build. Whether stage 1 changed that is UNSURE (S221 needs the status bar message in that case).
- **The Run's start bundles side effects (BF-G23):** `app/test_mode/engine_run.rs:104 start_run` calls `action_state::clear` (:119), module reload, keep-alive, OSC reload, scripts, outputs, sinks and the trace tap. Preview must not take that path.
- **Global state (BF-G24):** `actions/src/action_state.rs:25 REGISTRY` (`register` :36, `clear` :44; read by OSC Feedback and Home cards, 09 S157, S158) and `actions/src/macro_action.rs:622 PLAYING` (a count across all threads). Neither knows Preview. S251 needs Preview's boxes kept out of both.
- **The live layer to reuse for lights (S239-S241):** `app/flow_editor_host/live.rs:15-23` (`LiveObserver` hands each `PathRecord` to the window's sink); `ui/flow_editor_window/lights.rs` (165); `qml/FlowLive.qml`. The axis rate is in `live.rs` (Trace's rate, 16 S110).
- **The editor's run state:** `ui/backends/flow_editor.rs:21-57` (`FlowEditorEnv`, `FlowRunState {running, paused, mode}`); `app/flow_editor_host/env.rs:42 gate_state` (the one reading of the active mode for gates). S232 (lanes follow Preview's mode) plugs in here.
- **Menus and words:** `qml/FlowMenuBar.qml:87` View menu (no Preview row); `qml/FlowStatusBar.qml` (96); `ui/flow_editor_window/status.rs:80-105 status_json` (no Preview parts); `run_word` "Running" / "Stopped" (:93), which S212 extends to "Stopped · Preview".
- **Start of the profile:** `qml/MainRun.qml:12 toggleRun`; the API's `run start` (13 S24). 13 S183 says every way of starting must stop Preview first, so the hook belongs below the QML (in app).
- **Threads:** `core/threads.rs` (`gremlin_core::threads`); 16:229 says a Preview `Wiring` runs on the input thread while stopped, or on one thread started through `threads`.

### What's missing

1. **Core Preview engine** (a new core module; 16:54 "C7"):
   - builds from the open profile like the Run, with the same left-out rules, with `ObserverSet::Own`, `Outputs::recording_with_host` and an `InputStateTable`;
   - starts in the Startup Mode with nothing held (S224, S225);
   - presses and releases by hand, an axis value, hand-set states (S226-S228);
   - Release all (S233, S234) and Stop (S215);
   - rebuilds on each edit, letting go of everything (S253), and keeps its own mode and pause (S235, S236).
2. **App host:** one Preview thread (S205) with `run_due_timers`; stop Preview before any Run start (06 S204, 13 S183, 16 S216); keep Preview out of `action_state` and `PLAYING` (S251, BF-G24); a Map to Logical Device inside Preview with the 8-hop limit (06 S206, S238).
3. **Would-send list:** every output kind (S244); time to the millisecond, what and where from (S243); "would ..." words (S245); red for outputs this PC lacks (S246); the Not in Preview line (S247); cleared on stop (S248); edits keep old lines (S254).
4. **A guard test over every registered kind:** nothing Preview does reaches a real output (S249; 16 section 11 "a guard over every kind in the registry").
5. **Editor UI:**
   - View › Preview (checkable) and the menu-bar word (S211-S213);
   - the Preview bar with Mode, Release all and Stop Preview (S217);
   - the status bar's "Preview · Mode <name>" and "Last: ..." (S218);
   - clicking control boxes, the axis slider, hand-state lines, Setup double-click (S226-S230);
   - lanes "active in Preview" (S232);
   - lights and the Wait "round 3" (S239, S240);
   - editable while on (S252).
6. **Ids:** `flowEditor.preview.start/stop/press/release/set/mode/releaseAll` (13 S181, 16 S256), plus their `action_ids.txt` lines.

### Size

Like Stage 1's ENGINE and RECORD (each about 8-12 files with large tests) for the core, plus slices of EDBACK and EDFRAME for the window. That is ~5 writer groups: core Preview engine; global-state guards and the output guard test; app host, thread and stop-before-run; editor backend (bar, status, hand states, would-send model); editor QML. About 10-12 new files, 15-18 changed (`runtime.rs` only if an entry is needed, `action_state.rs`, `macro_action.rs`, `engine_run.rs` or the run-start path, `backends/flow_editor.rs`, `flow_editor_host/env.rs`, `flow_editor_window.rs`, `status.rs`, `lights.rs`, `flow_editor_model.rs`, `FlowMenuBar.qml`, `FlowStatusBar.qml`, `FlowBox.qml`, `FlowLane.qml`, `FlowSetupPanel.qml`, `flow_actions.js`, `action_ids.txt`), and 6-8 test files plus the per-kind guard. This is the largest group. A contract may split it at the [core] / [ui] line.

### Design questions (not decided)

1. **Preview's thread.** a) The input thread, while the profile is stopped. b) Its own thread through `gremlin_core::threads`. (16:229 allows both; S205 only says "never the window's".)
2. **Keeping Preview out of `action_state` (09 S157, S158).** a) A per-wiring state registry. b) A flag on the build so Preview's boxes do not register. c) Preview clears and restores the registry (risky while the Run is stopped).
3. **Macro `PLAYING`.** a) Count per wiring. b) Preview's macros do not count. c) A check first of what waits on it (BF-G24 says UNPROVEN).
4. **Where "stop Preview before starting" lives.** a) In the app's run start (covers the API, the tray and the button). b) In each caller.
5. **Source of the would-send lines.** a) `Recorder` and `HostRecorder` (what was sent) joined with the path record (where it came from, S243). b) The path record only. (UNSURE: `Recorder` may not carry a time per send.)
6. **The axis rate for Preview's hand-moved axis (S241).** a) The same rate code as the live layer (`live.rs`). b) Preview's own.
7. **A builder error that fails the whole build (BF-G23, S221).** a) Keep "Preview does not turn on" with the status sentence. b) Make the build leave out the failing box like an unfinished one (this changes the Run too, so it needs the user).

## G. The logic checker: hints (stage 3)

Five hints about likely mistakes, worked out when the connections change. They never block anything. They show as amber marks, a "Hints: n" count, next and previous, and Ignore This Hint (kept in the profile) with Show Ignored Hints. Health keeps the one Used twice rule.

### Statements

| Page | S | Line | Stage | Gist |
|---|---|---|---|---|
| 01 | S161 | 822 | stage 3 | Search tags rows Used twice (inherited counted); this rule has one owner, Health's, and the editor's hint 3 asks it (stage 3 part). |
| 01 | S274 | 891 | stage 3 | Health does not show the Binding Flow Editor's hints (a Condition with nothing on false, a timing box fed by two controls, a box nothing reaches, one press reaching a box... |
| 01 | S275 | 892 | stage 3 | Used twice has one owner, Health's rule (the same output sent by two or more different inputs in the same mode, inherited bindings counted, S161). |
| 04 | S11 | 251 | stage 1 (mentions 3) | Save lists unfinished boxes; a box reached only through one stays and shows the "nothing reaches this box" hint, which comes with stage 3. |
| 04 | S71 | 336 | stage 1 (mentions 3) | Deleting a box removes it and its connections in one step; boxes after it show the "nothing reaches" hint (stage 3). |
| 05 | S47 | 498 | stage 1 (mentions 3) | Deleting a box: the boxes after it stay and show the "nothing reaches" hint (the hint is stage 3). |
| 13 | S182 | 398 | stage 3 | The hints are declared. 'flowEditor.hints.next' and 'flowEditor.hints.previous' (a click on "Hints: n" in the status bar goes through them), 'flowEditor.hints.ignore {hin... |
| 13 | S188 | 404 | stage 1 (mentions 3) | bindings.disconnect keeps a box nothing reaches any more; its hint (16 S265) comes with stage 3. |
| 16 | S9 | 268 | stage 1 (mentions 3) | Deleting a box leaves the boxes after it, which show the checker's "nothing reaches" hint (stage 3). |
| 16 | S82 | 402 | stage 1 (mentions 3) | Delete removes boxes and connections in one step; boxes after show the "nothing reaches" hint after a short pause (stage 3). |
| 16 | S257 | 999 | stage 3 | The Flow Editor should check the open profile's connections and show hints about likely mistakes, and a hint should never stop anything: not editing, saving, starting the... |
| 16 | S258 | 1000 | stage 3 | The checker should work out its hints when the connections change (an edit, an Undo, a Redo, a profile opened) and not on every press, so presses made in a Run or in Prev... |
| 16 | S259 | 1001 | stage 3 | Hints should not be saved in the profile and should not be in History, with one exception: an ignored hint (S269) is kept in the profile. |
| 16 | S260 | 1002 | stage 3 | A hint should show as an amber ! mark on the box it is about, with the hint's sentence as a note when you hold the pointer over the mark; selecting the mark's box should ... |
| 16 | S261 | 1006 | stage 3 | Hint 1, a Condition with nothing on false: the Condition's box should get a mark with the note "When the test is false nothing happens: nothing is connected to false." Th... |
| 16 | S262 | 1007 | stage 3 | Hint 2, a timing box fed by two controls: a Tempo, a Double Tap or a Macro that repeats while held, with connections from two or more different controls, should get a mar... |
| 16 | S263 | 1008 | stage 3 | Hint 3, two controls setting one output: when two different controls in the same mode, inheritance counted, set the same vJoy button, axis or hat, Logical Device control ... |
| 16 | S264 | 1009 | stage 3 | Hint 3 and Health's Used twice (01 S161, S197) should be the same finding, so the editor and the Health window never disagree about which bindings use one output twice. |
| 16 | S265 | 1010 | stage 3 | Hint 4, a box nothing reaches: a box with no connection leading to it from any control, directly or through other boxes, should get a mark with the note "Nothing reaches ... |
| 16 | S266 | 1011 | stage 3 | The mark for a box nothing reaches should appear only after the box has stayed unreached for a short pause after the last edit, so a box just dropped on the chart does no... |
| 16 | S267 | 1012 | stage 3 | Hint 5, one press reaching a box twice: when two or more connections from one control, through different paths in the same mode, reach the same box that keeps a memory or... |
| 16 | S268 | 1013 | stage 3 | The checker should add no hint for a binding whose output isn't found, a binding with no actions or a control that isn't plugged in; Health keeps those three checks (01 S... |
| 16 | S269 | 1017 | stage 3 | A hint's mark should have a menu (right-click) with Ignore This Hint. |
| 16 | S270 | 1018 | stage 3 | View › Show Ignored Hints should be a checkable item that shows the marks of ignored hints again, greyed; with it selected, the mark's menu should offer Stop Ignoring Thi... |
| 16 | S271 | 1019 | stage 3 | The Flow Editor's status bar should show "Hints: <n> (click to go through them)", counting the hints of the whole open profile that are not ignored, and nothing at all wh... |
| 16 | S272 | 1020 | stage 3 | Holding the pointer over "Hints: <n>" should show the tooltip "Next hint". |
| 16 | S273 | 1021 | stage 3 | Each click on "Hints: <n>" should select the next hint's box, bring it into view and show its note, in the order of the chart (mode lanes top to bottom, controls, then le... |
| 16 | S274 | 1022 | stage 3 | A click that goes to a hint whose box the filter hides should widen the filter to show it, as a view change only that is not an Undo step. |
| 16 | S275 | 1023 | stage 3 | Hints should be the same with Preview on: Preview's presses do not change them, and a hint's mark shows beside the lit path. |
| 16 | S276 | 1024 | stage 3 | Each hint gesture should be a declared control-API action (13 S119, S120): 'flowEditor.hints.next' and 'flowEditor.hints.previous' (a click on "Hints: <n>"), 'flowEditor.... |
| 16 | S316 | 1126 | stage 1 (mentions 3) | Converter keeps unused library actions as unreached boxes; the "nothing reaches" hint arrives with stage 3. |

The seven "stage 1 (mentions 3)" rows are stage 1 statements that promise the "nothing reaches this box" hint (S265) later. They need nothing new beyond hint 4, but their tests should gain the mark once G is built.

Other tagged lines:
- entry-points row 16:183 ("Status bar hint count ... (stage 3)");
- the owns rows 16:142-144 (hints never saved; an ignored-hint mark on the box, skipped by History; Show Ignored Hints in the window memory);
- 01:1082 ("Stage 3: the one owner of Used twice and the hints' place");
- 01:1466 (question 42 a: "Health owns Used twice, the editor's hint asks it");
- glossary 296;
- picture `08-flow-editor-hints.png`.

### What exists tonight

- **Used twice (hint 3's owner):**
  - `core/health.rs:910-955 fn used_twice(rows: &[Row]) -> Hits` is **private**. It answers per Health row index with a sentence, not per box.
  - Inherited bindings are already counted: rows are copied into inheriting modes with `inherited_from` (`health.rs:777-812`), so 01 S161's "inherited counted" exists. The stage 3 part is "one owner, the hint asks it".
  - `health.rs` is 1119 lines.
  - Health counts every `sends-output` reference: keys, mouse buttons and Send OSC included (`core/usages/actions.rs:183`, `:199`, `:284`; vJoy `:215`, Xbox `:255`, Logical Device `:272`). Hint 3 (S263) says "Keys, mouse buttons and OSC messages are not counted", but S264 says hint 3 and Used twice "should be the same finding". See question 1.
- **Graph walks for hints 4 and 5:** `core/flow/graph.rs:192 reach`, `:226 covered_by`, `:264 is_covered`, `:270 starts_reaching`, `:369 on_paths_to`. `FlowGraph::unreached` was deleted in stage 1 (FX-FLOW, 16:95); `flow_edit.rs` has `lane_unreached` (16:78).
- **Registry facts for hints 2 and 5:** `core/action_registry.rs:77 keeps_memory`, `:80 is_timing_box`. "A Macro that repeats while held" depends on the Macro's settings, not only its kind.
- **Mark slot on a box:** `ui/flow_editor_window/chart.rs:655-662` already puts `mark {kind: "error"|"warning", text}` on a box (cannot-send and loop). `qml/FlowBox.qml:134-140` draws it. A hint mark needs a third kind (amber) and a menu.
- **Status bar:** `ui/flow_editor_window/status.rs:80-105 status_json` has no hints part; `qml/FlowStatusBar.qml` (96).
- **Health stays separate (01 S274):** Health's loop line (stage 1, `core/health/loops.rs`) is a fault, not a hint.
- **Profile storage for an ignored hint (S259, S269):** no field exists in the version 17 reader or writer (`core/profile_xml/read.rs`, `write.rs`; `grep -i ignore` finds nothing for hints). History skips places through `core/history_profile.rs:415 only_places_changed` and `core/flow/places.rs:13 strip_places`; an ignored-hint mark must be skipped the same way (16:143).
- **Window memory for Show Ignored Hints:** the editor's panel and view memory (`ui/device_map/options.rs`, `qml/FlowPanelState.qml`).

### What's missing

1. **The checker module in core** (not `health.rs`, 16:53 "C8"), worked out on each change of connections (S258). The hints:
   - hint 1: a Condition with nothing on false (S261);
   - hint 2: a timing box fed by two controls, with Smart Toggle left out (S262);
   - hint 3: two controls setting one output, from Health's rule (S263, S264);
   - hint 4: a box nothing reaches, shown after a short pause (S265, S266);
   - hint 5: one press reaching a box twice (S267);
   - none of Health's three checks (S268).
2. **A box-level answer from Used twice** that both Health and the checker read (01 S275). It needs `used_twice` split out of `health.rs` first (a pure move; 1119 lines).
3. **Ignored hints in the profile:** a field per box and hint kind; saved; marks the profile changed; no History entry (S269, S259); Show Ignored Hints and Stop Ignoring (S270).
4. **Editor UI:**
   - the amber mark with its note (S260);
   - "Hints: n" with the tooltip "Next hint" (S271, S272);
   - next and previous in chart order, widening the filter as a view change only (S273, S274);
   - the same with Preview on (S275);
   - nothing in Health (01 S274).
5. **Ids:** `flowEditor.hints.next/previous/ignore/showIgnored/list` (13 S182, 16 S276).

### Size

Like Stage 1's HEALTH (8 files: a new core module, its tests, the ui and app ports, one QML file, one Python test), plus a FORMAT slice for the ignored field, plus an EDBACK/EDFRAME slice for marks and the count. That is ~3 writer groups: core checker and the Used twice split; the ignored-hint field and History skip; editor backend and QML. About 5-7 new files, 10-12 changed (`health.rs` and its split, `profile_xml/read.rs` and `write.rs` or `flow/xml.rs`, `history_profile.rs`, `chart.rs`, `status.rs`, `flow_editor_window.rs`, `flow_editor_model.rs`, `FlowBox.qml`, `FlowCanvasMenu.qml`, `FlowMenuBar.qml`, `FlowStatusBar.qml`, `flow_actions.js`, `action_ids.txt`), and 4-5 test files (one fixture per hint, the ignore round trip and History skip, the Health agreement test, UI pins).

### Design questions (not decided)

1. **Hint 3 against Health's Used twice (possible spec conflict).** Health counts keys, mouse buttons and Send OSC as outputs (`core/usages/actions.rs:183` keyboard, `:199` mouse, `:284` Send OSC, all "sends-output"); S263 excludes them; S264 says one finding. a) The checker asks Health's rule and filters to vJoy, Logical Device and Xbox outputs. Health and the editor then differ on keys (this may break S264's "never disagree"). b) Health's Used twice also stops counting keys, mouse and OSC (this changes built behaviour on page 01, so it needs the user). c) Hint 3 counts what Health counts (this changes S263, so it needs the user). **This needs the user's word.**
2. **Where an ignored hint is saved.** a) A child or attribute on the box in the version 17 layout (an addition; reported under R-3 as an addition). b) A profile-level list of (box id, hint kind). c) A format version bump to 18. Note: S269 says "on that box and that kind of hint".
3. **The "short pause" before hint 4's mark (S266).** a) A QML timer in the view, tested with the window's clock. b) A backend time stamp per box, tested with a fake clock. USER.md says no timers in tests, so a fake clock or an injected clock either way.
4. **Where the checker runs.** a) The main thread on each change (16:231 says move it off only if slow). b) Off-thread from the start.
5. **Hint 2's "Macro that repeats while held".** a) Read the Macro's repeat setting in the checker. b) Add a registry hook for "is timing given these settings".

## Appendix A. Every statement found (171), with its tag as written

The group letter is the section above. Tags are copied as written. A row with "(stage 1 tag; ...)" is a stage 1 statement whose text says a part comes with stage 2 or 3.

| Page:line | S | Group | Tag(s) as written |
|---|---|---|---|
| 01-app-shell.md:640 | S65 | B | (not built yet: BINDING-FLOW stage 1 for **Binding Flow Editor**, stage 2 for **Action Library**); (not built yet: tour build wave 1) |
| 01-app-shell.md:641 | S66 | C | (not built yet: BINDING-FLOW stage 1) |
| 01-app-shell.md:749 | S212 | A | (not built yet: tour build wave 1); (not built yet: BINDING-FLOW stage 2) |
| 01-app-shell.md:792 | S124 | A | (not built yet: BINDING-FLOW stage 2 for the **Action Library** folder, stage 1 for the **Old layout (before Binding Flow); (not built yet: tour build wave 1) |
| 01-app-shell.md:822 | S161 | G | (not built yet: BINDING-FLOW stage 3) |
| 01-app-shell.md:875 | S258 | B | (not built yet: BINDING-FLOW stage 2) |
| 01-app-shell.md:879 | S262 | B | (not built yet: BINDING-FLOW stage 2) |
| 01-app-shell.md:890 | S273 | D | (not built yet: BINDING-FLOW stage 2) |
| 01-app-shell.md:891 | S274 | G | (not built yet: BINDING-FLOW stage 3) |
| 01-app-shell.md:892 | S275 | G | (not built yet: BINDING-FLOW stage 3) |
| 04-profile-modes.md:251 | S11 | G | (not built yet: BINDING-FLOW stage 1) |
| 04-profile-modes.md:336 | S71 | G | (not built yet: BINDING-FLOW stage 1) |
| 05-actions-editors.md:498 | S47 | G | (not built yet: BINDING-FLOW stage 1) |
| 06-runtime-outputs.md:368 | S201 | F | (not built yet: BINDING-FLOW stage 1) |
| 06-runtime-outputs.md:371 | S204 | F | (not built yet: BINDING-FLOW stage 3) |
| 06-runtime-outputs.md:372 | S205 | F | (not built yet: BINDING-FLOW stage 3) |
| 06-runtime-outputs.md:373 | S206 | F | (not built yet: BINDING-FLOW stage 3) |
| 08-history-pack-automap.md:281 | S150 | D | (not built yet: BINDING-FLOW stage 2) |
| 08-history-pack-automap.md:353 | S64 | D | (not built yet: BINDING-FLOW stage 1) |
| 08-history-pack-automap.md:373 | S149 | D | (not built yet: BINDING-FLOW stage 2) |
| 09-osc-sound-misc.md:614 | S199 | F | (not built yet: BINDING-FLOW stage 3) |
| 09-osc-sound-misc.md:615 | S200 | D | (not built yet: BINDING-FLOW stage 2) |
| 10-device-library.md:251 | S69 | D | (not built yet: BINDING-FLOW stage 2) |
| 10-device-library.md:265 | S83 | D | (not built yet: BINDING-FLOW stage 2) |
| 10-device-library.md:266 | S84 | A | (not built yet: BINDING-FLOW stage 2) |
| 13-control-api.md:341 | S125 | D | (not built yet: BINDING-FLOW stage 2) |
| 13-control-api.md:378 | S162 | B | (not built yet: BINDING-FLOW stage 1) |
| 13-control-api.md:380 | S164 | D | (not built yet: BINDING-FLOW stage 1; the drop is stage 2) |
| 13-control-api.md:388 | S172 | D | (not built yet: BINDING-FLOW stage 2); (not built yet: BINDING-FLOW stage 1) |
| 13-control-api.md:392 | S176 | B | (not built yet: BINDING-FLOW stage 2); (not built yet: BINDING-FLOW stage 1) |
| 13-control-api.md:394 | S178 | C | (not built yet: BINDING-FLOW stage 2) |
| 13-control-api.md:395 | S179 | B | (not built yet: BINDING-FLOW stage 2) |
| 13-control-api.md:396 | S180 | D | (not built yet: BINDING-FLOW stage 2) |
| 13-control-api.md:397 | S181 | F | (not built yet: BINDING-FLOW stage 3) |
| 13-control-api.md:398 | S182 | G | (not built yet: BINDING-FLOW stage 3) |
| 13-control-api.md:399 | S183 | F | (not built yet: BINDING-FLOW stage 3) |
| 13-control-api.md:404 | S188 | G | (not built yet: BINDING-FLOW stage 1) |
| 16-binding-flow.md:268 | S9 | G | (not built yet: BINDING-FLOW stage 1) |
| 16-binding-flow.md:350 | S58 | C | (not built yet: BINDING-FLOW stage 1) |
| 16-binding-flow.md:354 | S60 | D | (not built yet: BINDING-FLOW stage 1) |
| 16-binding-flow.md:402 | S82 | G | (not built yet: BINDING-FLOW stage 1) |
| 16-binding-flow.md:503 | S126 | D | (not built yet: BINDING-FLOW stage 1) |
| 16-binding-flow.md:523 | S143 | B | (not built yet: BINDING-FLOW stage 1 for Binding Flow Editor, stage 2 for Action Library) |
| 16-binding-flow.md:524 | S144 | B | (not built yet: BINDING-FLOW stage 1 for Binding Flow Editor, stage 2 for Action Library) |
| 16-binding-flow.md:525 | S145 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:526 | S146 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:532 | S149 | B | (not built yet: BINDING-FLOW stage 1) |
| 16-binding-flow.md:539 | S151 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:546 | S152 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:553 | S153 | B | (not built yet: BINDING-FLOW stage 1 for Plain actions, stage 2 for flows) |
| 16-binding-flow.md:560 | S154 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:567 | S155 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:580 | S157 | B | (not built yet: BINDING-FLOW stage 1 for Find, Fits and Plain actions; stage 2 for the rest) |
| 16-binding-flow.md:588 | S158 | B | (not built yet: BINDING-FLOW stage 1 for fold, pin, width and Find; stage 2 for Show and Level) |
| 16-binding-flow.md:604 | S161 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:612 | S162 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:619 | S163 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:627 | S164 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:633 | S165 | E | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:640 | S166 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:645 | S167 | B | (not built yet: BINDING-FLOW stage 1 for Plain actions, stage 2 for flows) |
| 16-binding-flow.md:651 | S168 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:658 | S169 | A | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:662 | S170 | A | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:670 | S171 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:677 | S172 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:681 | S173 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:686 | S174 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:691 | S175 | A | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:697 | S176 | A | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:704 | S177 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:710 | S178 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:717 | S179 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:721 | S180 | A | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:728 | S181 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:734 | S182 | A | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:740 | S183 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:746 | S184 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:753 | S185 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:759 | S186 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:765 | S187 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:770 | S188 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:777 | S189 | D | (not built yet: BINDING-FLOW stage 1 for Enter on a Plain action in the panel; stage 2 for the window) |
| 16-binding-flow.md:784 | S190 | D | (not built yet: BINDING-FLOW stage 1 for Plain actions, stage 2 for flows) |
| 16-binding-flow.md:789 | S191 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:796 | S192 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:802 | S193 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:807 | S194 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:816 | S195 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:824 | S196 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:830 | S197 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:839 | S198 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:844 | S199 | D | (not built yet: BINDING-FLOW stage 1 for the panel's Plain actions, stage 2 for the rest) |
| 16-binding-flow.md:852 | S200 | D | (not built yet: BINDING-FLOW stage 1 for Plain actions, stage 2 for the rest) |
| 16-binding-flow.md:858 | S201 | B | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:865 | S202 | D | (not built yet: BINDING-FLOW stage 1 for a Plain action, stage 2 for a flow) |
| 16-binding-flow.md:870 | S203 | D | (not built yet: BINDING-FLOW stage 1 for a Plain action, stage 2 for a flow) |
| 16-binding-flow.md:875 | S204 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:879 | S205 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:884 | S206 | C | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:888 | S207 | D | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:895 | S208 | E | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:904 | S209 | E | (not built yet: BINDING-FLOW stage 2) |
| 16-binding-flow.md:913 | S210 | B | (not built yet: BINDING-FLOW stage 1 for the panel's Plain actions, Find and Fits; stage 2 for the rest) |
| 16-binding-flow.md:929 | S211 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:930 | S212 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:931 | S213 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:932 | S214 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:933 | S215 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:934 | S216 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:938 | S217 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:939 | S218 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:943 | S219 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:944 | S220 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:945 | S221 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:946 | S222 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:947 | S223 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:948 | S224 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:949 | S225 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:953 | S226 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:954 | S227 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:955 | S228 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:956 | S229 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:957 | S230 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:958 | S231 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:959 | S232 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:960 | S233 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:961 | S234 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:962 | S235 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:963 | S236 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:964 | S237 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:965 | S238 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:969 | S239 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:970 | S240 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:971 | S241 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:972 | S242 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:973 | S243 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:974 | S244 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:975 | S245 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:976 | S246 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:977 | S247 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:978 | S248 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:982 | S249 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:983 | S250 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:984 | S251 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:988 | S252 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:989 | S253 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:990 | S254 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:991 | S255 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:995 | S256 | F | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:999 | S257 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1000 | S258 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1001 | S259 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1002 | S260 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1006 | S261 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1007 | S262 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1008 | S263 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1009 | S264 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1010 | S265 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1011 | S266 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1012 | S267 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1013 | S268 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1017 | S269 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1018 | S270 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1019 | S271 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1020 | S272 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1021 | S273 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1022 | S274 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1023 | S275 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1024 | S276 | G | (not built yet: BINDING-FLOW stage 3) |
| 16-binding-flow.md:1126 | S316 | G | (not built yet: BINDING-FLOW stage 1) |

## Appendix B. Tagged lines that are not statements

| Where | What it says (short) | Group |
|---|---|---|
| 16:3 | Page header: BINDING-FLOW not built yet (to-do 249, tour list T30) | all |
| 16:171 | Entry points: Tools > Mapping > Action Library (stage 2); the palette finds it | B |
| 16:174 | Entry points: a library item dropped on a binding row (stage 2) | D |
| 16:180 | Entry points: View > Preview, control-box presses, axis slider, hand states, mode picker, Release all, Stop Preview (stage 3) | F |
| 16:181 | Entry points: Save as Flow, Import, Export, inserting, the window's double-click, every drag (stage 2) | C, D |
| 16:183 | Entry points: the status bar's "Hints: N" and Ignore This Hint (stage 3) | G |
| 16:141-146 | Owns rows: Preview's state; hints; the ignored-hint mark; the editor's view memory; the library items; the window's Show and Level | F, G, A, B |
| 16:1160 | BF-G23 [3] Preview needs a build-only wiring (`start_run` bundles side effects) | F |
| 16:1161 | BF-G24 [3] Global state Preview can touch (`action_state` REGISTRY, macro PLAYING; UNPROVEN) | F |
| 16:1162 | BF-G25 [3] `output.rs` 1472 lines; Preview's fakes go elsewhere | F |
| 16:1165 | BF-G28 [2] the Action Library window is its own file; fixed folder, no setting (answer 45) | A, B |
| 16:1176 | BF-G39 [2] the starter flows: the lead drafts, the user sees pictures first (answer 43) | E |
| 16:1221 | BF-W2-13 (not tagged; stage 1 open): the library row's `Drag.Internal` drag has never run in a built program | D |
| 16:1329 | Decision J a: the Action Library item and the drop on a row come with stage 2 | B, D |
| 16:1383 | Answer 44: stage 1 ships the panel's Plain actions, Find and Fits; the Library item and row drop are stage 2 | B |
| 16:1450 | Question 8: `flowEditor.connection.fromSetup` comes with stage 2 | D |
| 16:1460 | Question 18: `show`, `level` and `flowEditor.library.open` come with stage 2 | B |
| 01:1082 | Gap BINDING-FLOW-01-UNBUILT: stage 2 = Tools › Mapping › Action Library, the window's memory, the folder, red items after an insert; stage 3 = one owner of Used twice, the hints' place | A, B, D, G |
| 01:1093 | Status note: stage 2 and 3 parts stay open | all |
| 01:1234 | Tests to write: the Action Library row absent before stage 2 (S257, S258) | B |
| 01:1466 | Decisions: question 41 a (no Library in Save Diagnostics), 42 a (Health owns Used twice), 44 a (the Library item at stage 2), 45 a (fixed folder) | A, B, G |
| 06:205 | Section 4: Preview's engine entry (`Wiring::build` with recording outputs) is stage 3 | F |
| 08:584 | BF-PLAN-FLOW (open, stage 2): the plan answers for a pack and a Library Copy, not yet for a flow | D |
| 08:588 | BF-PLAN-FLOW stays open (stage 2) | D |
| 09:100 | Section 2: the page's part is "not built yet: BINDING-FLOW stages 1 to 3" | D, F |
| 10:39 | File table: `<data folder>\action library\` (stage 2) | A |
| 10:91 | Section 2: `LibraryBefore.qml` gets the insert title (stage 2); the Action Library folder row (stage 2) | A, D |
| 10:369 | BINDING-FLOW-LIB (open): S69 Insert, S83-S87 not built, stages 1 and 2 | A, D |
| 10:385 | Status: the Insert side of S69 and the window side (S83, S84, S86) stay stage 2 | A, D |
| 13:518 | BINDING-FLOW-13-IDS (open, stages 1 to 3): `action_ids.txt` still holds the old ids; the new ones come per stage | all |
| `claude/glossary.md` 101, 291 | Preview (the word's new sense) (stage 3) | F |
| `claude/glossary.md` 265 | The Before box, now also for an insert (stage 2) | D |
| `claude/glossary.md` 285, 288 | Flow; open end (stage 2) | A, C |
| `claude/glossary.md` 289, 290 | Action Library window and panel; what it shows for one item (stage 2) | B |
| `claude/glossary.md` 296 | Hints (stage 3) | G |
| Code: `core/wiring/observe.rs:10`, `core/wiring/runtime.rs:45` | "Preview in stage 3" (the own observer list) | F |
| Code: `qml/FlowMenuBar.qml:8` | Stage 2 rows (Save as Flow…, Insert › Flow…) are not shown | C, D |
| Code: `qml/FlowLibraryPanel.qml:12`, `:269`; `ui/flow_editor_window/library_panel.rs:3-6` | No (i) button and no Open Library before stage 2 | B |
| Tests: `test/unit/test_flow_editor_ids.py:11`, `:61-67`, `:180-183` | Stage 2 ids and rows pinned as absent | B, C, D |
| Tests: `test/unit/test_open_ids.py:194`, `test/unit/test_help_show_links.py:337` | No `tools.actionLibrary` and no Help link before stage 2 | B |

## Appendix C. Excluded on purpose (so nothing is lost)

- `(not built yet: BINDING-FLOW stage 1)` alone: 437 tags. These are Stage 1's. The 15 of them whose text names a later stage are in the groups above as "mentions".
- Other "not built yet" wordings that are not BINDING-FLOW stage 2 or 3:
  - tour build wave 1 (24, plus 1 "tour build ...");
  - tour build wave 2 (2);
  - plain "(not built yet)" (11: 03:638, 04:134-136, 09:181, README:18, 20, 26, 30, 36; all stage 1 or older batches);
  - batch Q (1), batch R (1), SF3 fix (1), SAVE-WAIT (1), VIEWER-COMPLAINT to-do 211 (1), gap RENAME-LIBRARY-ONLY (1), batch NF2 / SENS-UI (1), "closes when the batch build and the tests pass" (1).
- "stage 2" belonging to other projects:
  - PYSIDE-WRAPPERS stage 2 (01:123, 131, 967, 1019, 1116; 02:85; 03:72; 04:12, 33, 40, 500; 05:93, 111, 112, 122, 131, 883; 06:59, 614; 07:55; 08:55; 09:83; 12:72; README:174, 176);
  - the Sensitivity window's plan 2 (05:70, 1054, 1056, 1060; README:195, 197).
- Drafts under `claude/drafts/2026-12-23-binding-flow/` (`16-library-flows.md`, `16-preview-hints.md`, `changes-06-08.md`) also carry stage 2 and 3 tags. They are the drafts of the pages above, not the spec, so they are not counted.

## Method notes

- The parser and the selection scripts are in `/var/tmp/aibox-scratch/master/s2/helper/scripts/` (read-only use of the tree; uv-managed Python 3.14 with `-I`). The parsed statements are in `stmts.json` (2311 statements on 15 pages) and the selection is in `sel.json` and `rows.json`.
- Line numbers are those of tonight's copy. The map says "line numbers drift; re-check them before a step starts" (16:3).
- Size figures count files and writer groups against the Stage 1 groups named in page 16 section 2 and the Stage 1 contract sections 2 and 11. They are not hours.
