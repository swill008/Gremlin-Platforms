# RECHECK: the fixes to the BINDING-FLOW spec against ACCURACY-REVIEW.md (2026-12-23)

RECHECK (Opus). Started 16:53, ended 17:02 (shell clock). Read-only: nothing in the spec was edited.

How: the review-time pages were rebuilt from the reviewer's `d-*.diff` files (applied to HEAD in `spec-final/rt/`) and diffed word by word against the working tree of `E:\RustBuild\wt\spec-bf` (01, 04, 05, 08, 09, 10, 13, README, glossary; 06 was not touched by the fixers). Page 16 is untracked, so it was read whole, with `scratchpad/fix16.py` (the page-16 fixer's script) as the list of its edits. Every changed cross-reference was opened and checked. README counts were recounted for 01, 04, 05, 06, 08, 09, 10, 13 and 16 (all match). The action count was checked in the code (`action_plugins/` 27 folders with Reference; 27 with Wait in its place).

## Counts

| | fixed | partly | not fixed |
|---|---|---|---|
| Blockers B1-B14 | 11 | 3 (B6, B7, B10) | 0 |
| Should-fix S1-S23 | 17 | 6 (S4, S8, S11, S13, S14, S21) | 0 |
| Nits N1-N13 | 12 | 1 (N1) | 0 |
| **All 50** | **40** | **10** | **0** |

New problems made by the fixes: 8 (1 blocker, 3 should-fix, 4 nits). Missed by the review (there before the fixes): 8 (5 should-fix, 3 nits).

## Finding by finding

Line numbers are the current working tree's.

| Id | Status | Where (file:line) | Note |
|---|---|---|---|
| B1 | fixed | 05:457 (05 S20) | toolbar button now "opens it as it was left, and everything the first time (16 S141)" |
| B2 | fixed | 01:595 (01 S53) | lists the row menu's Insert; was-note says Add Action is now Insert |
| B3 | fixed | 16:293 (S76) | points to S46 with its condition |
| B4 | fixed | 16:281 (S70); glossary:287 | wording nit in the glossary row: new problem 6 |
| B5 | fixed | 16:309 (S83) | S128's title form |
| B6 | partly | fixed: 16:712-715 (S194), 16:735-741 (S197), 09:608 (S200), 13:385 (S177). Left: 08:363 (08 S149), 10:261 (10 S83), glossary:259 | Decision 4 makes a missing Logical Device or OSC input or target a reason to open the box, but 08 S149 ("opens only when the flow needs a choice (a vJoy device this PC lacks, a mode the profile lacks, an output the profile already uses)"), 10 S83 and glossary row 259 still give the closed list of three. A flow whose only problem is a missing OSC input opens the box by 16 S194 and not by 10 S83. **Fix:** add "a Logical Device or OSC input or target the profile lacks" to the three lists (blocker until done). |
| B7 | partly | fixed: 16:437 (S149), 13:372 (S164), 13:373 (S165 removed). Left: 13:75 | 13 section 2 still says `qml/control_menu.js` gets "the page keys' `editInFlow`, `insertItem` and `insertBox` actions". **Fix:** drop `insertBox` there. The two statements also disagree on `item`'s form: new problem 2. |
| B8 | fixed | 13:383 (S175) | greys only S172, S174 (less `box.edit`), `flow.insert`, `row.insertItem` and the insert drags; save, import, export, the panel and the drops onto Mine stay |
| B9 | fixed | 16:255 (S58), 16:609 (S177), 16:658 (S185), 13:386 (S178) | File menu once; Import Flow… on the window's button and the panel's menu. The new 13 S178 wording gives the window's button a second id: new problem 3 |
| B10 | partly | fixed: 16:182 (S15), 16:255 (S58), 13:382 (S174). Left: 05:526-529 | The removal notes of 05 S60a, S60, S60b and S61 still say "duplicating is copy and paste of boxes". **Fix:** "Duplicate copies the box (16 S15)" in the four notes. |
| B11 | fixed | 09:495 (S129) | the three exceptions named, 16 S126 |
| B12 | fixed | 08:266 (S142), 08:575 (BF-HIST-UNREACHED closed) | as decision 1 (04 S14 checked: "belongs to the binding and mode it was placed in") |
| B13 | fixed | 09:606 (S198), 09:825 (BF-OSC-FBFORM), 09:946 | "to be confirmed" and "Needs the user's confirmation" gone; but S198 now names the wrong menu item: new problem 1 |
| B14 | fixed | 13:153, 13:265 (S58 (4)), 13:275 (S68 `settings_open`), 13:318-320 (S110-S112), 13:326 (S118), 13:510 (gap closed) | 05 S21 and S33 checked as the right targets. Related gap the review missed (page 15's pane check): missed item 3 |
| S1 | fixed | 09:99, 433, 495-497, 501, 534, 601, 602, 605-608, 826 | all 18 changed; each new target opened and right (S313, S149, S126, S136, S145, S91, S138, S307, S312, S154, S83, S245, S249-S251, S194, S198) |
| S2 | fixed | 10:39, 247, 262, 264, 265 | S170, S194, S303, S304, S97: right |
| S3 | fixed | glossary:9, 147, 195, 259, 280, 283, 286 | S57, S212, S310, S148, S194, S265, S41: right |
| S4 | partly | fixed: 16:265 (S63) / 16:781 (S204), 16:413 (S131), 16:418 (S133), 16:660 (S185), 16:864 (S232), 16:869 (S237), 16:875 (S240). Left: 16:262 (S61) | S61 still says "owned by the changes-01-13 page". **Fix:** "13 S161-S186". The S63/S204 drop on empty chart now "does nothing", recorded in section 12 (see new problem 8). |
| S5 | fixed | 05:460 | 01 S145 (tool window place): right |
| S6 | fixed | README:115-130, 329 | every row recounted by script; 9 rows checked here, all match (2308 S). Line 329 still says every cross-reference is a real statement number, which is not yet true (S4 and missed item 1) |
| S7 | fixed | 05:148, 05:421 (S3), 05:437 (S191), 05:1070, 16:32, 16:409 (S127), 16:1067 (BF-G33) | 27 everywhere; matches the code |
| S8 | partly | fixed: 16:43 (section 2: "36 ids go (S150)"), 13:374 (S166 adds `editor.bindingAction`, keeps the Chain's two sequence ids). Left: 16:107 (section 4: "25 old tree-editor ids go (BF-G12)"), 16:1046 (BF-G12: "36 ... go with the tree editor" and then lists only the 25), 16:1087 (section 11: "the 25 ids gone"), 13:374 ("That is 36 ids in all, as 16 S150 says": S150 gives no total) | **Fix (nit):** one wording: "36 ids go (25 of the tree editor, `editor.bindingAction`, 2 of Reference, 8 of the pick lists; 16 S150)" in section 4, BF-G12 and section 11; 13 S166 "as section 2 of page 16 counts". |
| S9 | fixed | 16:866 (S234), 16:869 (S237) | Hold / Count / Toggle |
| S10 | fixed | glossary:95, 283, 289; 01:612 (S65), 01:764 (S124) | stage tags right |
| S11 | partly | fixed: glossary:290 (box-menu item dropped), glossary:286 (no "or Any"). Left: glossary:166 | Row 166 now says "in the order of 16 S132" but lists **Delete actions…** before **Module Setup…** and **Appearance…** (S132 puts it red and last) and lists **Clear Name**, which S132 leaves out. **Fix:** follow S132's order; and add **Clear Name** to 16 S132 after Rename (it is on the Device Bindings menu today, PB2; S132 drops it without a decision). Row 286 also keeps a defect the review missed: missed item 2. |
| S12 | fixed | 16:255 (S58), 16:259 (S60) | "from stage 2 (01 S66)" |
| S13 | partly | fixed: 16:173 (S9), 16:307 (S82), 16:708 (S193). Left: 04:237 (04 S11), 04:322 (04 S71), 05:490 (05 S47) | the three stage-1 statements on 04 and 05 still state the hint with no stage. **Fix:** add "(the hint comes with stage 3)" after "(16 S265)" in each. |
| S14 | partly | fixed: 16:1038 (BF-G4), 16:1068 (BF-G34), 16:1049 (BF-G15). Left: 16:154 (RB8) | RB8 still says "01 S53 keeps the word 'tick'" and "01 S53 says 'select' when it is touched". **Fix:** "01 S53 now says 'select'". |
| S15 | fixed (decision 8's scope) | 16:469 (S154), 583 (S172), 588 (S173), 618 (S178), 648 (S183), 667 (S186), 785 (S205); section 12 row 16:1226 | all seven tagged and listed once. Outside decision 8 and left as they were: S254 (16:895, "a small detail decided in this part"), S270 (16:923, "this part's detail"), 01 S268. The lead may add them to the same row or leave them. |
| S16 | fixed | 13:377 (S169) | `followPresses`; zoom, panel and Show rows served by named actions |
| S17 | fixed | 13:380 (S172), 381 (S173), 388 (S180) | `moveEnd` gone everywhere (grep: none left); `fromSetup` onto an open end only |
| S18 | fixed | 04:289 (S49) | "**OK** in a box's settings (which open to read)" |
| S19 | fixed | 04:144 | update window first, refusal after Not Now |
| S20 | fixed | 05:586 (S105), 05:471 (S34) | S105 still ends "an action that builds child actions doesn't forward `reads_axes_of`" (nit, same old words) |
| S21 | partly | fixed: 08:339 (S60). Left: 16:1039 (BF-G5) | BF-G5 still says "a pack label's format is the program's version (`device_pack/read.rs` 290-295)". **Fix:** "a pack label carries the pack number (`GMAP_VERSION`, 2), not the profile's version". 08 S60's new wording: new problem 7. |
| S22 | fixed | 16:234 (S49) | visible effects only; declared facts pointed to section 3 |
| S23 | fixed | 01:863 (S274) | hint 5 added |
| N1 | partly | fixed: 16:153 (RB7), 16:1047 (BF-G13). Left: 16:59 | section 2 still names `core/screen_saver/disabler.rs:90` (the script's replace missed it because the line has `app/src/program_bus.rs:61`). **Fix:** drop it or say `HelperConnection`. |
| N2 | fixed | 16:1049 | 206-211 |
| N3 | fixed | 16:34, 16:1050 | both 276-298 |
| N4 | fixed | 16:33, 16:1066 | 415 lines; `library.adopt` at 8 and 37 |
| N5 | fixed | 16:46 | glossary rows 95, 146, 345, 359 checked: right |
| N6 | fixed | glossary:288; 16:77, 103, 922, 923, 929; 13:390 | Title Case everywhere (grep: no lower-case form left) |
| N7 | fixed | 16:900 (S256), 16:929 (S276), 13:377 | match 13 S181 (`device, control, value?, held?`) and S182 (`hint`) |
| N8 | fixed | 16:423 (S138), 16:348 (S98); 16:247 (S54 already refers to S141, S142) | |
| N9 | fixed | 16:828 | "The ids are 13 S176 and S179." |
| N10 | fixed | 16:844 (S218) | sentence removed; leaves S218 with no full stop: new problem 7 |
| N11 | fixed | 13:277 (S70), 08:350 (S71) | |
| N12 | fixed | 09:824 | written as the consequence of answer 20 a |
| N13 | fixed | 05:488 (S45), 05:614 (S125) | |

## New problems made by the fixes

| # | Level | File:line | Problem | Fix |
|---|---|---|---|---|
| 1 | blocker | 09:606 (09 S198) | The Feedback row's form is now "opened from the OSC row menu (**Edit Settings…**)". **Edit Settings…** is the OSC input row's item for the input's own settings (09 S135, 09:29, 40 `applySettings`, Shaping; 16 S125); a Feedback row has its own menu with **Open** (glossary row 162; 09 section 4, HEAD line 32 and 178). One gesture would open two different forms. The old text said "by the row menu". | "opened from the feedback row's menu (**Open**) or by a double-click or Enter on the row". BF-OSC-FBFORM (09:825) and the D-BINDING-FLOW line (09:946) say "the OSC row menu"; add "the feedback row's" there too. |
| 2 | should-fix | 16:437 (S149) against 13:372 (13 S164) | `item` at stage 1: 16 S149 says "an action kind's shown name", 13 S164 says "an action kind (an action tag from `actions.types`)". Decision 5 says only "an action kind". | Page 13 owns the shapes: 16 S149 "`item` is an action kind (its tag from `actions.types`, 13 S164) at stage 1 ... or an Action Library item's shown name at stage 2". |
| 3 | should-fix | 13:386 (13 S178) against 13:387 (13 S179), 16:819 (16 S210) | 13 S178 now gives `flowEditor.flow.import` to "Import Flow… on the Action Library window's button and the panel's menu", while S179 gives the window's **Import Flow…** to `actionLibrary.importFlow`, and 16 S210 says the window's actions use the `actionLibrary` key and only the panel's use the editor's. Two ids for one button. | 13 S178: "`flowEditor.flow.import {path}` (Import Flow… on the docked panel's menu, 16 S185; the window's button is `actionLibrary.importFlow`, S179)". |
| 4 | should-fix | 16:739 (S197) | "**Insert** adds what is checked": glossary row 248 rejects "check" for a checkbox (select / clear), decision K. | "adds what is selected" (as 09 S200 says). |
| 5 | nit | glossary:287 | The new text says "inherited from <mode>" is "a lane's title and the inherited chip, 16 S69, S73, S74"; the lane title is "inherits from <parent>" (16 S69, and the end of the same row). | '"inherited from <mode>" is only the inherited chip (16 S74); a lane's title says "inherits from <mode>" (16 S69)'. |
| 6 | nit | 08:339 (08 S60) | "An old pack (a number below 3), Library configuration or profile is found by its shape, not by this number" defines the old pack by the number it says is not used. | "An old pack, Library configuration or profile is found by its shape, not by this number (16 S279); a pack that says 2 is in the old layout and is converted first (S151)". |
| 7 | nit | 16:844 (S218) | After N10's cut the statement ends "(for example "Last: Key F5 (Wait, round 3)")" with no full stop. | Add the full stop. |
| 8 | nit | 16:265 (S63), 16:1226 (section 12 row) | "A Setup control dropped on empty chart does nothing" was decided by the S4 fixer, not one of the lead's nine decisions; it is recorded with the decided details. | Report it to the user with the other details (decision 8's list). |

## Missed by the review (there before the fixes)

| # | Level | File:line | Problem | Fix |
|---|---|---|---|---|
| 1 | should-fix | 16:334 (S92), 336 (S93), 347 (S97), 372 (S107), 376 (S109), 378 (S110), 383 (S114), 449 (S151), 483 (S156), 600 (S175), 699 (S191), 719 (S194), 753 (S199), 761 (S200), 995 (S302) | 15 more references to draft pages, the same defect as S61 (S4): "changes-04-05 C9", "changes-06-08 N14", "change C3", "the 06-08 part's" and so on. README:329's "real statement numbers" is not true while they stay. | Replace each with the real statement it means (for example 04 S49 for "changes-04-05 C9", 10 S69 for "change C2", 05 S6 for "change C5"; the rest to be looked up in the merged pages), as S4 did for S61. |
| 2 | should-fix | glossary:286 | "the false point of a mode test is labelled **any other mode**" with no condition: the same defect as B3 (P3 as taken). | Add "(only when the Condition holds nothing but the mode test, 16 S46)". |
| 3 | should-fix | 15-plugins.md:262 (PLG-PANE-CHECK) with 13:265 (13 S58 (4)) | The plugin Applier refuses an add while a page's action pane has unsaved edits (`plugins_port::install_pane_check`, `control_layout_model.rs`). 13 S58 (4) now says the refusal is "a box's settings dialog ... has edits not applied" and "the same ... as the plugin Applier (15 S9)", but no page says the Applier's pane check changes when the pane goes. | A BINDING-FLOW gap on page 15 (or 16 section 10): the pane check becomes the settings-dialog check, stage 1; page 15 then joins the change list. |
| 4 | should-fix | 01:613 (01 S66) against 16:255 (S58), 259 (S60), 311 (S84), 609 (S177) | 01 S66: "Menus should show only what can be used now; nothing is greyed out", with one exception (the Device Mapping Editor's Edit items). The Binding Flow Editor greys Save as Flow…, Insert while running and Undo / Redo while a dialog is open, and S58 now cites 01 S66 beside "greyed". | Ask or record: 01 S66 gains the Binding Flow Editor as a second exception (it has the Device Mapping Editor's frame, 16 S57), or the rows hide. |
| 5 | should-fix | 16:483 (S156) | "Touches: 05 S53 and 01 S53 (the Add Action Menu list)": 05 S53 is Map to vJoy's "⚠ <Control>". | 05 S6. |
| 6 | nit | 08:363 (08 S149) against 16:713 (S194) | 08 S149 lists "modes the flow tests or changes that the profile lacks" with Create; 16 S194 and S196 open the box only for a mode the flow tests. A flow whose Change Mode names a missing mode gets no box by S194. | Say once whether a missing Change Mode target is a reason (05 S93 ignores it at run time, so probably not: then 08 S149 says "tests"). |
| 7 | nit | 16:1080 (section 11, Engine) | Wait's old words ("while held", "until pressed again") and "Any" for the mode test, as S9 and S11 fixed elsewhere. | Hold / Count / Toggle; "several modes (any of them)". |
| 8 | nit | 16:193 (S23) | "the lists Description and Dual Axis Deadzone hold today": the Description action holds no list (S48 and S129 do not name it). | Check which kind is meant and name it. |

Note: the shell commands of this recheck were not piped through `tools/agent_log.py` (CLAUDE.md working standard 3).
