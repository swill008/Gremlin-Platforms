# CONFIRM: second fix round of the BINDING-FLOW spec against RECHECK.md (2026-12-23)

CONFIRM (Opus), read only: nothing in `E:\RustBuild\wt\spec-bf` was edited. Started 17:07, ended 17:14 (shell clock).
Line numbers are the working tree's. Scripts: `scratchpad/spec-final/confirm/refs16.py`, `refsall.py`, `spot.py`.

## Counts

| Group | items | fixed | partly | not fixed |
|---|---|---|---|---|
| Partly-fixed findings from RECHECK (B6, B7, B10, S4, S8, S11, S13, S14, S21, N1) | 10 | 8 | 1 (S8) | 1 (S11) |
| New problems 1-8 | 8 | 8 (8 kept by lead decision d, recorded) | 0 | 0 |
| Missed items 1-8 | 8 | 7 | 1 (missed 4) | 0 |
| **All 26** | **26** | **23** | **2** | **1** |

Sweep: (1) no draft-page reference is left on any page; README:329 mislabels one design reference. (2) 260 "16 S<n>" references, 128 targets, 0 missing; 30 spot-checked, 28 right, 2 off. All 1138 cross-page references in changed lines checked: 1 broken (16 S313). (3) Four contradictions are left: the Before box mode words on 13 S177, the greyed-items list on 01 S66, Clear Name, and the hint's stage on 13 S188. The README gap counts are stale.

## Item by item

| Id | Status | Where (file:line) |
|---|---|---|
| B6 | fixed | 08:363 (08 S149), 10:261 (10 S83), glossary:259: all four reasons, "a mode the flow tests" |
| B7 | fixed | 13:75 lists `editInFlow` and `insertItem` only |
| B10 | fixed | 05:526-529 "Duplicate copies the box (16 S15)" |
| S4 | fixed | 16:261 (S61) "13 S161-S186" |
| S8 | **partly** | fixed: 16:43, 16:107, 16:1046, 16:1088. Open: see below |
| S11 | **not fixed** | glossary:166 now follows S132's order, but Clear Name was removed from the glossary row instead of being added to 16 S132. See below |
| S13 | fixed | 04:237, 04:322, 05:490 |
| S14 | fixed | 16:154 (RB8) |
| S21 | fixed | 16:1039 (BF-G5) |
| N1 | fixed | 16:59 (only `pipe.rs:486` and `program_bus.rs:61`, both checked in the code) |
| New 1 | fixed | 09:606 (S198) feedback row's own menu **Open**, double-click or Enter; 09:825; 09:946 |
| New 2 | fixed | 16:437 (S149) and 13:372 (S164) agree (a tag from `actions.types`) |
| New 3 | fixed | 13:386 (S178): the panel's menu only; the window's button is `actionLibrary.importFlow` (S179) |
| New 4 | fixed | 16:739 (S197) "adds what is selected" |
| New 5 | fixed | glossary:287 |
| New 6 | fixed | 08:339 (08 S60) |
| New 7 | fixed | 16:844 (S218) ends with a full stop |
| New 8 | kept (decision d) | 16:265 (S63), 16:781 (S204), recorded at 16:1227 with decision 8's details |
| Missed 1 | fixed | S92 16:333, S93 :335, S97 :346, S107 :371, S109 :375, S110 :377, S114 :383, S151 :444, S156 :477, S175 :596, S191 :694, S194 :712, S199 :749, S200 :757, S302 :995: all real statement numbers now |
| Missed 2 | fixed | glossary:286 (only when the Condition holds nothing but the mode test, 16 S46) |
| Missed 3 | fixed | 15:263 (gap BINDING-FLOW-PANE-CHECK), 15:341 (section 12 row), 16:1074 (BF-G40), 16:1068 (BF-G34 names 15), 16:1123 (decision K row). The README counts did not follow: sweep item R1 |
| Missed 4 | **partly** | 01:613 (01 S66) gains the second exception (decision a). Open: see below |
| Missed 5 | fixed | 16:477 (S156) "05 S6" |
| Missed 6 | fixed | 08:363 "modes the flow tests ... (a Change Mode target ... is not a reason, 05 S93)" (decision b) |
| Missed 7 | fixed | 16:1081 Hold / Count / Toggle; "several modes, any of them" |
| Missed 8 | fixed | 16:193 (S23) names the Chain and Hat Buttons only |

## Still open, with the fix

1. **S11, Clear Name (should-fix; change control).** 05 S132 (05:622) is still in force: the Device Bindings menu has **Clear Name** "as on the Logical Device, Keyboard and OSC pages". 16 S132 (16:417) lists the shared four-page menu "in this order" without it, and this round also took it out of glossary:166 (HEAD had it). No decision drops it.
   **Fix:** in 16 S132 put **Clear Name** after **Rename** ("**Rename**, **Clear Name**, **History**, **Find uses…**"). Put it back in glossary:166 at the same place. Or ask the user whether it goes, and then retire 05 S132.

2. **Missed 4, 01 S66 (should-fix).**
   (a) The change is not recorded. 01:613 has no `[changed 2026-12-23, lead's decision (a), D-BINDING-FLOW ...]` and no `(was: one exception, the Device Mapping Editor's Edit items (07 S135))`. S66 is also missing from the page's BINDING-FLOW lists (01:201, gap 01:1054, section 12 01:1417) and from page 16 section 12.
   (b) The exception names only three greyed items. Page 16 greys more menu items: **View › Preview** while running (S213, 16:836), **Undo** while running when the newest step is a wiring change (S93, 16:335), and the editing rows while running (S92, 16:333; 13 S174's Duplicate and Delete are `enabled: false`).
   **Fix:** make the exception general, like the Device Mapping Editor's: "... and the Binding Flow Editor, which has the Device Mapping Editor's frame (16 S57), greys the menu items that can't be used now (for example Insert, Delete, Duplicate and View › Preview while the profile is running, 16 S60, S92, S213; Undo and Redo while a settings dialog is open, 16 S84, or while running when the newest step is a wiring change, S93; Save as Flow… while no boxes are selected, S58)". Keep the sentence about items that are not shown before stage 2.
   (c) Decision (a) asks the greyed rows to cite the exception. S60 (16:259, "greyed while the profile is running (16 S92)") and S84 (16:311) don't. **Fix:** add "(01 S66)" to both.

3. **Before box mode words (should-fix; decision b).** 13 S177 (13:385) still lists "a mode the profile lacks", which takes in Change Mode targets. **Fix:** "a mode the flow tests that the profile lacks". Note: the answers table row 51 (16:1183) is the record of the answer and can stay as it is.

4. **S8, id count (nit).** 13 S166 (13:374) says "That is 36 ids in all, as 16 S150 says", but S150 (16:438) lists the ids without a total. Separately, gap BINDING-FLOW-13-IDS (13:509) counts "25 tree-editor ids, 2 Reference ids, 8 pick-list ids", which is 35 and leaves out `editor.bindingAction`.
   **Fix:** 13 S166 "as section 2 of page 16 counts (16 S150 lists them)". In 13:509 add "`editor.bindingAction`".

5. **Hint stage (nit).** 13 S188 (13:396, stage 1) says a box nothing reaches "is kept and shown as such (16 S82)". The hint comes with stage 3. **Fix:** "is kept (its hint, 16 S265, comes with stage 3; 16 S82)".

6. **Broken cross-reference (should-fix).** 16 S313 (16:1021) says "Touches: 09 S48, S72a, S72b", but page 09 has no S72a or S72b; they are 08 S72a and S72b (08:352-353). **Fix:** "Touches: 09 S48, 08 S72a, S72b".

7. **Two spot-check targets off (nit).**
   - 16 S150 (16:438) cites "16 S61" for the open id that replaces `editor.bindingAction`. S61 is the general rule that every control is a declared action. **Fix:** "13 S162", as 13 S166 says, or "16 S149".
   - glossary:284's row heading "(16 S24)" names only the loop rule. **Fix:** "(16 S24, S29, S32)": Wait is S29, its repeat words S32.

8. **README (R1, should-fix: counts).**
   - The page 15 row's Gaps should go from 8 to 9 (BINDING-FLOW-PANE-CHECK is open), and the page 16 row's from 33 to 34 (BF-G40 is open). Total open gaps: 182 to 184.
   - README:329 still says "39 gaps BF-G1 to BF-G39, of which 33 are open": it should say 40 gaps (BF-G1 to BF-G40), 34 open.
   - README:329 also calls "(C9)" on page 16 line 55 a draft label that must be replaced. C9 is the design's component number, like C6, C7, C8 and C11 on 16:52-56 (`plans/2026-12-23-binding-flow.md` lines 297-327). **Fix:** drop the "except ..." clause.
   - BF-G40 and BINDING-FLOW-PANE-CHECK are one gap under two ids. Either count both, or have one point to the other and count it once.

## Sweep detail

1. **Draft references.**
   - "changes-0", "changes-1": none on any page (only README:329, which describes them).
   - " C[0-9]" and "N[0-9]" in this batch's lines: all of them are either design component or decision numbers (C2-C12, R6, R7) or older tracker tags (`[tracker: N1]`, `C2` and so on). Page 16 has no numbering table of N labels.
   - The only other draft-style wording is "the library part's", "the model part's" and "this part's" (16:259, 302, 923). These name page 16's own parts and are not draft pages.
2. **"16 S<n>" references.**
   - All 260 resolve to a **S<n>** on page 16.
   - Spot-check of 30 (20 from other pages, 10 from page 16): 28 say what is cited; the 2 that don't are item 7.
   - Cross-page "NN S<n>" in every line this batch added or changed: 1138 checked, the only broken one from this batch is item 6. The other two flagged forms predate the batch: `02 S154, S238` at 01:721 and 756 means 01 S238.
3. **Contradictions on the points this batch touched.**
   - Before box rule: 08 S149, 10 S83, 10 S69, glossary:259, 16 S194-S197 and 09 S200 agree; 13 S177 is left (item 3).
   - Row Insert id: one id, `<page>.row.insertItem`, on 16 S149, 13 S164/S165/S175/S180, 13:75, 09:99 and 09:827; no `insertBox` or `addAction` left except as removed ids.
   - Duplicate: 16 S15, S58, S131 note, 13 S174, glossary:291 and 05 S60a-S61 agree; no "copy and paste" left.
   - Feedback row's form: 09 S198, 09:825 and 09:946 agree (feedback row's own **Open**, double-click, Enter).
   - Greyed menu items: item 2.
   - Mode gate words: 16 S69-S74, glossary:287 and section 12 answer 24 agree ("active", "active (inherited by <child>)", "not active"; chip "inherited from"; lane "inherits from").
   - Stage tags of the hint: 04:237, 04:322, 05:490, 16:173, 16:307, 16:708 and 01 S274 are right; 13 S188 is left (item 5).
4. **Optional nit (not in the 26).** 16 S163 (16:524-528, "goes round again while held") and S209 (16:809-814, "Wait 200 ms while held") use the plain words that glossary:284 drops for Wait. The glossary's caption form is "200 ms · Hold".

Note: the shell commands of this check were not piped through `tools/agent_log.py`.
