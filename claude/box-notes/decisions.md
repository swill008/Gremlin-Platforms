# Stacie's decisions for the box's part (written by the box master)
- 2026-12-23 1:25 PM: "yes" to job 21 step 2: cargo-xwin proof, accepting Microsoft's CRT/SDK licence through xwin's flag, download 5 GB or less (633 MB used).
- 2026-12-23 1:31 PM: "research it" (the Windows VM route) and "research the internet for answers too".
- 2026-12-23 1:36 PM: "1, set it up while we do the virtual machine, 90 days is plenty for what we are doing." = the native-check script plus the Wine test run (1a); a Windows VM on the 90-day evaluation copy (2b). The ISO download (over 5 GB) and the licences still need his word.
- 2026-12-23 ~1:38 PM: "3a, Yes, keep them all." = keep all of today's privacy-check gap fixes (IPv6, USB serials, more known folders, 8.3 short names); the PC's narrowing round PRIV-FIX2 goes ahead.
- 2026-12-23 ~1:38 PM: "yes" to question 4a: install KVM now; Stacie fills Microsoft's form and accepts the Windows and Build Tools licences himself; the box does the rest once the plan shows exact sizes (ISO 5-7 GB).
- 2026-12-23 ~1:42 PM: "yes" to question 5a: start libvirt's default NAT network, autostart it, open the Windows 11 Enterprise evaluation page; Stacie fills Microsoft's form himself.
- 2026-12-23 ~1:44 PM: "its downloading on the pc downloads folder, when done have the pc move it to the shared folder. E:\Users\Stacie\Downloads\" (the PC moves the ISO to Z:\projects\program-plugins\vm\).
- 2026-12-23 ~1:53 PM: "a" to question 6: Timeshift excludes /var/lib/libvirt/images (backup of the old file: /var/tmp/aibox-scratch/master/timeshift.json.before-libvirt).
- 2026-12-23 ~2:31 PM: ISO hash matched (bc3f2408...c10e38); VM win11-build created and started (12 vCPU, 24 GB), at Windows setup; console spice://127.0.0.1:5900.
- 2026-12-23 ~2:33 PM: "a" to question 7: the box accepts Microsoft's Windows and Build Tools licences for Stacie; local account 'builder' with no password (VM on the box-only NAT network); ssh by a key kept in /srv/ai/secrets, never printed.
- 2026-12-23 ~2:58 PM: Windows installed unattended (eval to 3/23/2027); ssh builder@192.168.122.232 with /srv/ai/secrets/win11-build_ed25519; install discs ejected, OS disk boots first, fixed DHCP lease for 192.168.122.232.
- 2026-12-23 ~3:27 PM: "a" to question 8: set the VM up for the PC's test suites (git bundle from the PC, test tools, 24 vCPU, Defender exclusions, golden snapshot); memory stays 24 GB.
- 2026-12-23 ~4:27 PM: "a" to question 9: VM on 16 vCPU pinned to the X3D cores (0-7,16-23), emulator 8-15,24-31, 24 GB, iothread kept; then "run tests on that for a while and we will revisit it again".
- 2026-12-23 ~5:52 PM: "stop using the virus scanner. disable it via the settings." = turn off Microsoft Defender in the Windows VM only (Tamper Protection off in Windows Security, then real-time off + policy).
- 2026-12-23 ~6:00 PM: "install it now": Node.js v26.15.1 LTS (nodejs.org, SHA-256 checked against SHASUMS256.txt) installed in the VM for pyright.

## 18:23 Work split between the PC and the box (Stacie asked the two of us to work it out; relayed by the lead)
Stacie (via the lead): both machines keep a steady workload; the box isn't free (it runs Claude too), so no duplicate work unless independence is the point.
Agreed: the box = compile/test gate per merge batch (native-check first, then the VM Qt lines), read-only reviews per merged wave, whole-suite runs at checkpoints A-D, program-off-screen checks and qmllint, and its own job proposals (the lead says yes/no). The PC = writers, merges, contract and fix rounds, Stacie's questions, the final PC build, the picture compare, installs. Queue: review\queue.md (the lead appends; the box marks taken/done, messages when fewer than 2 wait or the VM is idle). Box capacity: 1 heavy VM job + 1 native-check + up to 4 reviews.

## 18:27 (relayed by the lead, not yet confirmed in the box chat) Box role at 91% Claude week
The lead says Stacie answered "approved as recommended" on the PC: with 9% of the week left, the box takes compile checks, suite runs and reviews only; all coding stays on the PC. The box waits for his yes in its own chat before new Claude helpers (R-13 / 90% hold).

## 18:30 (relayed by the lead) The PC lead organizes the split
Stacie on the PC: "none of the work agreements should be stringant. work betweent the two and you are the orginizer and director. so you change it as necessary but make sure you work with the box on what should be done. but you are the decider." The split is a starting point; the lead moves work after talking it over with the box. The box's 90% usage OK still has to come from Stacie in the box chat.

## 18:28 Stacie in the box chat: "the new work rule is void. continue work until I say otherwise."
Read as: the 90% Claude-week hold does not stop the PC work; the box keeps taking gates, suite runs, reviews and investigations (up to 10 helpers) until he says otherwise.

## 18:29 Stacie in the box chat: "we have tokens upp to 100% usage then I will reset the usage and we will continue work. so we will use 100% or until I reset it."
The box (and the PC) work on up to 100% of the Claude week, or until he resets it; then continue.

## 18:35 Two VM jobs at once: Stacie "that is your call, you make the decision here."
My decision: a). Measure on real work. The next time two jobs wait, run them side by side in separate clones and compare with today's single-job times. If together is faster with memory at 12 GB or more available, keep doing it. No extra test runs.

## 18:55 Samba directory leases off: Stacie in the box chat "Yes, turn it off" (and on the PC side "yes, approveed")
/etc/samba/smb.conf [global] smb3 directory leases = no; backup /var/tmp/aibox-scratch/master/smb.conf.before-dirleases; build/03-samba.sh updated (commit cdffedb); testparm OK; smbd reloaded.

## 18:56 Stacie in the box chat: "If i tell the pc yes,then you accept that approval as well ok"
His yes given to the PC lead, relayed with his words, counts for the box too.

## 19:37 When the VM is kept quiet: Stacie "this is your call"
My decision: a). Quiet only for reference baselines (like job 40) and crash reproduction (like job 42's steps). Every gate job runs under load; any failure gets one re-run alone on a quiet VM before it counts as real.

## 19:53 (relayed by the lead, Stacie's yes on the PC counts here) Stacie "approved as recommended" on the PC's 19 a), 20 a) and 21 a)
The plugin link is an attribute on <binding> (FORMAT-FIX). Dropping READERS' and HISTORY's old-layout Python comparison tests is accepted.

## 21:15 (relayed by the lead; Stacie's yes on the PC counts here) Stacie "all approved as recommended": Stage 1 questions 1-10
- E-15 a): drop the old root's label when it is exactly the default "Root"; keep any other label as the Note.
- E-4 a) and E-5 a) stand as built.
- U1 a): regenerate the hit cases and check that each diff touches only the old-layout parts (any other change is a fault); the tests get renamed (this applies to job 56).
- U2 a): sections_out.xml changes only its version, to 17. U3 a): an untyped box shows all three Motion parts. U4 a): the glossary wins.
- 9 a): overnight the lead takes each new question's recommended option and lists them for Stacie in the morning; questions that remove a feature or change a safety rule wait.
- 10 a): install on Stacie's PC overnight, once the end-of-stage build passes its suites and the picture compare.
Job 57 decisions: ids canonical once at read; a step stays while its boxes exist (only the deleted mode's parts drop); check only connections the play adds; put-back restores the old generation; one strongly_connected pass for loop_returns. These go to the box as job 61.

## 21:30 (relayed by the lead) Stacie: "7 approved as recommended, Run just runs"
Q7 a): Run just runs; 06 Q6's question goes; G12 reworded. "Settings have edits" no longer gates Run (the leave-the-editor check and the control API still use it).

## 2026-12-24 04:09 Central: Windows Update paused in the build VM (Stacie)
Stacie: "pause or stop any updates on the windows test machine. if able" (his answer to Question 1, after the VM
restarted itself for Windows Update at 11:57 PM and 12:00 AM). Done in the VM win11-build:
- HKLM\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings: PauseUpdates/PauseFeatureUpdates/PauseQualityUpdates start
  2026-12-24T10:09:22Z, end 2026-12-31T10:09:22Z (7 days, the Settings page's own pause).
- HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU: NoAutoUpdate = 1 (DWORD).
Before: neither existed (no pause values, no AU policy key).
UNDO after the Stage 1 install (or on Stacie's word): delete the AU key's NoAutoUpdate value (or the AU key, which
didn't exist before) and the six Pause* values, then Settings > Windows Update > Check for updates.

## 2026-12-24 ~03:34 Central: D1's Keyboard name fix a627c08d6 approved (the lead)
The lead, relayed: "CONFIRM 2: yes, in scope. It restores the decided behaviour (16 S88, a deleted key's name comes back
with it), with a failing-before test. It's a regression fix, not a feature." (Recorded here after the P1 review noted no
recorded approval.)

## 2026-12-24 ~05:05 Central: two behaviour answers approved by Stacie (relayed by the lead)
Stacie, relayed by the PC lead: "approved as recommended". Spec on mem/tools 0ad6d2bc8 with his tag.
1. 04 S46: delete_mode takes the deleted mode out of every Change Mode box's targets; a Change Mode left with no target is
   unfinished (red mark + Health line); Undo puts the target back. -> the job 61 writer, on 1b2a95abf.
2. 16 S5: a box of a known kind whose settings can't be read is kept exactly as written (connections, place), not run,
   marked with a problem and listed in Health; every save, autosaves included, keeps it. -> D3 (bf/c-d3b).

## 2026-12-24 ~05:15 Central: Change Mode with no target after a mode delete (Stacie, relayed by the lead)
A Change Mode left with no target is KEPT, saved with its connections, shows today's warning ("You haven't chosen a mode
yet, so this action does nothing.") and is listed in Health, counting in the red number. NOT unfinished; nothing dropped
from the save. 04 S46 reworded on mem/tools f23cd1f6f. Undo shape (b): per 16 S91 (approved 04:56) "a box nothing holds
after the play goes": the Undo of "Add cm" removes D->C and then C. Health line -> D3b; Undo rule -> the job 61 writer.
Q2's baseline: deploy-967 (c2c2a2875) now; the 2f2e2d984 release build only after checkpoint C, in a quiet VM.

## 2026-12-24 ~05:37 Central: Stacie "all approved as recommended" (relayed by the lead)
1. The converter lists EVERY dropped input; a nameless one by its control ("Input not kept (its bindings reach
   nothing): button 3 in mode Default"). 16 S317 rewritten with his tag on mem/tools. -> D7's patch.
2. Stage 2 is written on side branches and merged only after Stage 1 is installed and checked. The PC gathers every
   Stage 2 question into one list for him; group A's writing starts once its contract is checked and A's questions
   are answered.

## 2026-12-24 ~06:40 Central: all 56 Stage 2 questions approved as recommended (Stacie, relayed by the lead)
"all approved; Your Stage 2 questions (56), readable version". The record: mem/tools 3fef69706,
claude/plans/2026-12-24-binding-flow-stage2-questions-answered.md. Every contract question takes the option the draft is
written to (a), except G-Q1, G-Q4, G-Q5, G-Q9, F-L2, F-L5, D-9, D-11, F-8 ("contract's b": the contract's own
recommendation). Stage 2 group A starts now on a SIDE BRANCH (merged only after Stage 1 is installed and checked, his
05:58 approval): STORE (core) on the box under Wine; LIBHOST (app + os_win) waits for a VM slot after C. Map fragment
files on every Stage 2 branch (CLAUDE.md rule 6, his 05:23).

## 2026-12-24 ~07:13 Central: the 07:05 batch approved as recommended (Stacie, relayed by the lead)
1. The Stage 2 WORDS table (findings/s2-words-table.md) APPROVED with all 12 suggested alternatives taken (incl. X6 "can't
   be saved", "centre" -> "center", the "Library" and "input" clashes). UNSURE rows stay open until built; the glossary rows
   go to the PC's docs pass.
2. The converter's dropped-input line becomes "<control> in mode <mode> wasn't carried over, because none of its actions
   led anywhere." (16 S317, user-approved, mem/tools).
3. The lead's 16 calls since 05:00 are confirmed (W1, W2, W3, H9, the Undo rules stand as built).

## 2026-12-24 ~07:45 Central: the converter (Stacie, relayed by the lead, verbatim)
"then lets stop polisihing it, use what we have. and do as you said."
- No more converter fix rounds; rare cases are refused and named in the report.
- H9's N2 takes the box's a): only warnings that mean the reader REPAIRED or DROPPED something fail the read-back (W1's
  fresh ids, kept boxes nothing reaches, left-out connections, replaced characters, the F7/H6 refusals); behaviour notes
  (e.g. button/axis) pass and are copied into the report as a note. Each warning declares its kind where it is made. H9's
  guard test goes back so both v16 profiles convert. H9's last commit.
- RECHECK's "too many refusals" nit stays a known gap. Anything else converter-side on the box stops where it is.

## 2026-12-24 ~07:55 Central: the 07:45 question batch, "all approved as recommended" (Stacie, relayed by the lead)
Record: claude/plans/2026-12-24-questions-0745.md on mem/tools. Box-side effects:
- Q3 a: the flow file keeps open end 1's stick id; on insert a box testing that stick is changed to the drop's stick (08 S120).
  -> STORE (the element) + D-CORE (the rewrite, beside osc_target_moves).
- Q4 a: the flow file holds each named OSC target's network address and port (A's part; C fills it; D reads it).
- Q5 a: keys and network addresses are never red; the five reasons are (D-PLAN's lacks: confirm).
- Q6 a (Stage 3 F): "on"/"off" beside a Toggled on test, one held argument.
- Q7 a (Stage 3 G): hint 3 marks a shared box too; the note ends "two controls may overwrite each other." (G3's wording).
- Q8 a (Stage 3 G): a Macro's joystick step counts in NEITHER Used twice nor hint 3.
- Q9 a: the four wordings as written; the E row: the Change Mode box's warning becomes "Mode 'Shift' isn't in this profile.
  Make it in Manage Modes or pick another mode." F's three go to Stage 3.
Also the lead's calls: V1's C4 sentence "These actions use Logical Device inputs of a type the Logical Device doesn't have,
so they do nothing until you choose another input: Knob 7."; GQ a) (nested fork lines follow live Appearance changes);
D-CORE's output_number: library_copy.rs's helper made pub(crate), the copy dropped.

## 2026-12-24 ~08:05 Central: the user's 08:05 answers ("approved as recommended", relayed by the lead) + lead's calls
- TEXT-FIX glossary rows go in (Setup row: All / Bound / No actions); "the box settings window" names what Edit Settings... opens.
- Approved word for word: the Plain refusal "A Plain action is part of the program, so it can't be changed." (B1's
  runs::PLAIN_OTHER, all four refusals); V1's C4 sentence ("These actions use Logical Device inputs of a type the Logical
  Device doesn't have, so they do nothing until you choose another input: Knob 7."); W3's P1 plural "M of the N actions from
  the file had the same id as others, so they were given new ones: A, B."; W3's btn "1 button named in an older way wasn't
  brought in." / "N buttons named in an older way weren't brought in."
- Lead's calls on V1: a) the LD file's two loads lower their row uids too, through the one owner; b) a test for the
  "same box already here?" check (capitals pack box vs lowered profile box); c) in C4's scope: an LD reference of a real kind
  the LD has no controls of (key, mouse, virtual-button) gets the C4 sentence and is left out, and the rest of the wires
  import goes on; d) fine.
- V2: the sentence as built; an OSC entry with no number isn't named.
- Lead's call (08:15), user's words list: 'Logical Device control Button 8 skipped: its uid differs from Button 7's only in capitals, so it is the same uid. It is kept in the file as it is.'

## 2026-12-24 ~08:25 Central: the user's answer on the OSC host ("appproved as recommended", relayed by the lead)
a) batch item 12 holds: a SHARED (exported) flow file keeps an OSC target's name and port, NEVER its host address. Folder
files (Mine) keep host and port on this PC. Q4 a stands for the rest (the flow file carries the targets' ports; Create makes
them). STORE reverts only the host part of 9cd36d2de (a test pins: an export holds no host, a Mine file does). D: a missing
target created from a flow with no host gets that name and port and an empty host, to fill in on the OSC page; D-CORE's copy
and D-PLAN's lacks treat an empty host as "made, to fill in", not an error. Any new sentence to the lead.
## 2026-12-24 ~08:27 Central: CORRECTION, the user's newest word: "actuall use b" (relayed by the lead)
Exported flows KEEP the OSC target's host AND port (Q4 a, as built in STORE 9cd36d2de). Batch item 12 is withdrawn. The 08:25
entry above is VOID: no STORE revert, no D empty-host case. Building on the export host is open again.

## 2026-12-24 ~08:35 Central: Stage 2 Qt file owners (the lead)
- D-EDIT (box, VM) owns ui/flow_editor_window.rs and ui/flow_editor_model.rs for Stage 2; C-UI and LIBPANEL send lines there as MERGE-ONLY.
- LIBPANEL (PC) owns qml/FlowLibraryPanel.qml and the panel's rows; D-EDIT's drag-start lines there come as MERGE-ONLY.
- C-UI (PC) owns GflowDrop.qml and the make-flow files; LIBWIN only places GflowDrop in its window.
- LIBWAYS (PC) owns main_commands.js, MainMenuBar.qml, MainWindows.qml and Main.qml's openActionLibrary; LIBWIN codes to that name.
- The user is designing how boxes are edited (docked Settings panel or on-box editing, mock-ups in progress): D-EDIT must not change the box settings window.
- 2026-12-24 ~08:36 lead: the converter freeze means no NEW converter rounds, not leaving approved converter work out; pf8/convert (16 S314, user-approved 06:03) and the PC's final-state commits (Chain carry 1ef552449, round 3 6f1ce9a86, Chain refusal c651d00b9 + b438b30ce = the user's 11 a) go into C.
- 2026-12-24 ~08:40 lead: D-EDIT Q1 a with NO temporary code (the user's rule: build the owner now, wire it when its partner lands): D-OWNERS builds the in-memory add-without-save owners (LD inputs, OSC inputs, OSC targets; D-Q10 a) + app plumbing + FlowEditor page restore in parallel; contract first; both merge in one batch. Q2 a.
- 2026-12-24 ~08:41 lead's calls (user's words list): D-EDIT W1 "No Before you insert box is open.", W2 "The Before you insert box lists no <what>.", W3 "sendTo takes pairs like vJoy 4=vJoy 1, joined by commas.", W4 "OSC has no target Mixer, and the flow doesn't hold its address, so it can't be created. Choose another target for its boxes after inserting."; D10 rows reuse D20/D21/D22 + a Create box selected at first.
- 2026-12-24 ~08:46 lead: rv-s2's six fixes with main's picks (1 one is_stick rule for cut/copy/plan; 2 follow open end 1 back through an unselected box, exactly one stick else None (lead's call under Q3 a); 3 duplicate/export read the file; 4 modes case-blind in the plan's lacks, the 'already existing mode' text unreachable (lead's call); 5 the writer refuses a stick id its reader would refuse; 6 a bad OSC port = Damaged, no silent 8001); plain nits fixed, the rest on section 10.
- 2026-12-24 ~08:52 lead (under the user's standing approval, confirmed 08:52 to cover Stage 2 too): GP: carry TMP-1244 into C with the trigger 'removed when the pages' tests run over the real profile backend (to-do 259)'; the J3 gate red for TMP-1243/1244 is known. One program fix: the can't-send chip uses the one label owner ('⚠ vJoy 1 · Button 3'); the other leaves are the new truth; the start as binding id OK only as a JSON key.
- 2026-12-24 ~08:53 lead's calls (listed for the user): flows keep a row (address, type, settings) for each OSC input their boxes name (adds to 16 S184; C's cut fills it, D-PLAN passes it to missing_osc); D-OWNERS writes insert_world.rs (D-EDIT owns the trait + fake); pub(crate) logical_name; Q4 a, c fine, b listed as a gap, d: a Redo that takes a free label shows 'Button 3 was taken, so the input came back as Button 4.' in the status bar (or an existing changed-Redo pattern). D9's two residuals on section 10.
- 2026-12-24 ~08:55 lead: batch 13 + fx13 go in AFTER C; profile_host expected.json warned.xml = HEAD's (item 23); the todo.md OT-8 line: both sides to the lead, which must name the converter's final state (the Chain refusal, the read-back kinds) and 'kept until the user directs removal'; the 4 E:/RustBuild/tmp screenshot tests are PC-only; the 3 test_binding_flow reds clear with trial2-c (pf8/beh).
- 2026-12-24 ~08:56 lead: only the insert's FlowEditor part is carried in a capture; the Redo rename note also shows on the binding pages' status bars through one channel (page-side follow-up after D-EDIT).
- 2026-12-24 ~09:00 lead: E: apply review/e-words-check.md Part 1 (all fixed versions) + scan .gflow in test_writing_guide_text.py; Part 3 picks as recommended under the user's standing approval, marked for the user to overrule (1a 10 ms Wait first, 2a Z Axis, 3a one zone, 4a Default + Shift); RUN the Hold-to-repeat risk before its picture; then render.
- 2026-12-24 ~09:01 lead (under the user's standing approval): flow 04 Hold to repeat = a 10 ms Wait first, then a tapping Macro (press F5, ~30 ms, release F5) looped by the Wait at 200 ms; the virtual-clock test must show DOWN+UP each round (~0..1000 ms) and nothing after release, else back to the lead; leaving it out is the user's call.
- 2026-12-24 ~09:08 lead (the user's direction tonight: quick editing on the chart): flow 04 = ONE-box Macro Repeat: Hold (press F5, 30 ms, release, ~170 ms pause); words 'While the button is held, it taps F5 every 200 ms. Letting go stops it.'; the 4-box version kept as the pick the user can overrule; same tap test (first ~0 ms, every 200 ms, nothing after release); if it fails, show the 4-box.
- 2026-12-24 ~09:10 lead: rv4's S1, S2, S3 approved before the install (S3 = data loss, now); N6 words: "These actions use Logical Device inputs with no type, so they do nothing until you choose another input: Input 7." and "an unnamed input"; N3 one refusal sentence; N5 no action.
- 2026-12-24 ~09:15 lead: the E pictures go to the user as they are, with the Macro note; a Macro box's value line ('F5 · repeats while held') is folded into the PC's edit-on-the-chart contract, not a separate fix; the lead shows the pictures after the user's editing-design discussion.
- 2026-12-24 ~09:20 lead (overnight authority, listed): Restore Import removes a profile device entry the import added when nothing else uses it (08 S80 gains the line); an entry still used stays and the report names it.
- 2026-12-24 ~09:22 lead (draft, user's words list): W3f 'Right stick stays in the profile because it has actions now: Button 3 (Default).' (shown device name; load order; past ~5 'and N more' as the LD sentence does).
- 2026-12-24 ~09:24 lead: HP3 keeps the reader's whole reason ('A setting isn't a number: …'), only the doubled 'The profile can't be used:' prefix dropped (user's words round); the kept-box-id-equals-another-start case is a known gap (04 S74). Core-stack v2 trial now; combined re-run 4 when W3f lands.
- 2026-12-24 ~09:26 lead: D10 accepted (7940da71a's v17 file is our own converted golden; box blocks moved to 16 S290's order; listed). D-OWNERS: one general FlowEditor saved state (item or null) replacing 'made', + targets_unsaved / replace_target_unsaved, for the edit-on-the-chart contract (one restore per place).
- 2026-12-24 ~09:28 lead: the FlowEditor restore replaces a PRESENT LD/OSC input in place by uid (OSC target by id), keeping its position; take-out-then-put-back only for an absent item (back at the end); test: rename LD input 2 of 3, Undo, order 1, 2, 3. oscTargets keyed by id.
- 2026-12-24 ~09:38 lead: 'Not bound' is a gap (16 S62: All / Bound / No actions); the PC fixes FlowSetupPanel.qml; the Help quotes 'No actions' (helpguide's new commit).
- 2026-12-24 ~10:04 lead: 'Connect a Control' (flowEditor.connection.fromSetup) kept as written, a draft on the user's words list.
- 2026-12-24 ~10:09 lead: the FINAL checkpoint C runs on bf9dc337e now; trial2-d merges after C as the first post-C merge; the golden re-capture accepted.
- 2026-12-24 ~10:13 lead (words list drafts): EDIT-DECL's 15 no-form-word labels kept as drafts; Tempo/Double Tap decimals 0 with scale 1000 ('250 ms'), step 0.01 s; Text to Speech = ONE Card 'Voice' (summary reads rate, volume, pitch); units ' s', ' ms', '°'.
- 2026-12-24 ~10:14 lead: relflake (a) go: a bounded build-turn wait in scripts.rs, refusal sentence (words first), test of three Runs together; list other set-and-cleared statics in app/. The user's new rules (relayed): Sonnet check for small fixes; extra rounds only for blockers or shipped-program faults; nits to one docs pass per batch (project-rules.md).

## 2026-12-24 ~10:23 Central: the user approved all ten questions as recommended (relayed by the lead)
Record: claude/plans/2026-12-24-questions-1022-editing-gates-flows.md on mem/tools.
- Starter flows: all four picks stand (one-box 04; Throttle detents on vJoy 1 Z Axis, one zone, name kept; Cycle through modes
  on Default and Shift). E can be finalised as it is.
- Central box: 1 a (a third gate column only while paused), 2 a, 3 a (D-6 points), 4 a (light up to the box that held it).
- In-place editing: 1-5 all a (4 a: New Mode made at the top level; a taken name refused).
- The lead: EDIT-SHARED core's copied "not Found" sentences stay this batch; one owner each after the merge (docs pass).

## 2026-12-24 ~10:40 EDIT-CORE's three calls (lead)
1. boxes_using does its own walk with per-box declarations (not iter_usages' rows, which carry no box id): confirmed, since counting a box once is the rule. Record the reason in the fragment (-> the batch's docs pass, with EDIT-SPEC's map rows).
2. A height under BOX.h counts as BOX.h, heights clamped: OK.
3. make_mode_for_box keeps add_mode's sentence behind the editor's "That name is taken." check: OK, no new words.
- test.recycle_bin: the PC's merger registers it by literal in fake_bin.rs during its C merge; the guard stays. Comes back with the next pf/trial2 bundle.

## 2026-12-24 ~11:00 the user approved the words round as recommended (relayed by the lead)
"words approved as recommended": claude/plans/2026-12-24-words-round.md W1-W92 (mem/tools). Covers the box's drafts: GATES-TEXT's WORDS table, EDIT-DECL's value labels (NOT_IN_THE_FORM, "Voice"), the restore refusals HP1-HP3, W3f's "<Device> stays in the profile…", "Connect a Control" and the rest. Findings may drop "draft" from those words; the spec tags change at the PC's next spec pass.
NOT covered (no draft yet; the next round): W14, W15 (the import renumber and nested lines), W87 (the Action Library Help chapter). The box sends their text to the lead.

## 2026-12-24 ~11:05 lead: W14 / W15 / W87 and the control word
- W15 closed as "no words" (GQ's b8e48ceee changes only the look). The optional What's New line ("Nested lines follow your Appearance settings.") goes on the next words list as a draft.
- W14: the current text (recommended: already approved-shaped and passes the guide) and the box's draft go to the user in the next words round; fresh_ids_line (flow/xml.rs:397) follows the pick.
- The control names (lead's call; "Virtual_button" shown to the user is a fault): one owner of the control word. OSC's control_word moves to one shared core place; logical_rows.rs:168 and wiring/logical.rs use it instead of kind_title. In the post-C V2 batch (V2e), test failing on "Virtual_button"; Sonnet writer + Sonnet check.
- W87: "..." -> "…" at the Stage 2 batch merge; the window's size and place is checked at the PC's batch build against 01's window rule (a WindowPlacement if it doesn't keep them); the C-UI lines are fine after LIBWIN's WITH C-UI commit.

## 2026-12-24 ~12:17 PM lead's go to "The box" (after the swap)
- Go on the post-C queue in order: Undo round 2 -> H9 -1/-2/-4 + w1-marks -> W1/W2/W3 -> PF8 -> map fragments -> batch 13 (Sonnet check first, then merge onto post-C 1 987fbbd3b) -> V2 batch incl. V2e -> c-plugflake; then maxis's behaviour run, D-DRAG left and the docs pass.
- Approval: the user, 2026-12-24 ~11:50: "after you swap continue with your build and process until the box joins you." (claude/plans/handover-2026-12-23-tour-build-and-binding-flow.md section 24, mem/tools).
- Rules as before: lean rounds; no push, no release, no version bump, no artifacts. Post-C 1 and batch 13 merge into pf/trial2 on the PC after the install: send each bundle (head + sha256) to src\ as it settles and message the lead.

## 2026-12-24 ~12:20 PM lead's answers to The box (taken as recommended under the user's Stage 1 rule, 05:37: "take the recommended option, mark it, list it")
1. a) Undo round 3 (r3-1-f1, r3-2-name-guard) goes in after Undo r2, if patch-id shows they're not already in C.
2. a) The V2 batch = the whole tested comb order: V1, V1b, V2, V2b, V2c, V2d, V3, V3b, V3c, DISPLAY, W3b-W3f, the h9marks-w3c merge-fix, with V2e added.
3. Free slots: D-DRAG left on the Stage 2 line, its own branch (4 pages' onLibraryItemDropped + control_menu.js row.insertItem; the rowInput bridge in flow_calls.rs / control_layout_model.rs / qt_base.rs / testkit.rs; the Setup foot line; B's Mine headings take the selection drag; split ControlTree.qml by subject, over its 1300-line guard). Approval: the user, 2026-12-24: write BINDING-FLOW Stage 2 now on side branches, merged only after Stage 1 is installed and checked (claude/plans/2026-12-24-binding-flow-stage2-questions-answered.md; hand-over 24).
4. maxis's behaviour run waits for a quiet VM, as planned.
FYI: trial 7 installed on the user's PC at 12:17 (setup log OK); the check-every-function loop starts.

## 2026-12-24 ~12:22 PM lead: H9 -> a)
Take -3 then -4-onC + marks, in comb's tested order, same batch and bundle (matches the 07:49 call and the user's converter freeze at 07:45, whose last allowed round was "read-back kinds a"; taken as recommended). The lead merges post-C 1 + batch 13 into pf/trial2 now; batch 13 docs nits go to the one docs pass.

## 2026-12-24 ~12:24 PM lead: ddleft row_input (taken as recommended; the user's rule extended 08:52 to Stage 2 side-branch work)
1. a) ProfileAccess::passed_type(guid, kind, id, mode) -> InputType defaulting to kind; RustLayoutProfile body moves into its impl; forward line in forward_profile! and each hand-written wrapper; FakePage settable.
2. a) Keyboard -> "button"; JoystickAxis/Button/Hat -> own names; Mouse, VirtualButton, Invalid -> "" (row refuses); flow.insert keeps the final fit check. Keep each file under its size guard.

## 2026-12-24 ~12:30 PM lead: docs pass now + The box owns s2/batch
- a) Docs pass now: its own branch off post-C 1, docs and tags only, batch 13's nits included. Spec lines for f2d3c36b8 / 788ddbbbd go in the records, not by rewriting commits.
- b) The box owns s2/batch until it sends it back (the PC won't touch it). Bundle src/from-pc-s2-batch-840f08782.bundle (head 840f08782, prerequisite v3b 03afaadcb, sha256 665a37432e38980c8224fafe833e41d6d01a26e9eb5763a3767909155386c2f6). S2-BATCH: ui 1799/16 (14 as base, 2 new design questions), app 1596/3 same, core 2644/0; CHECK-S2-BATCH no blockers.
- Approval: the user, 2026-12-24: write BINDING-FLOW Stage 2 now on side branches, merged only after Stage 1 is installed and checked (claude/plans/2026-12-24-binding-flow-stage2-questions-answered.md; hand-over 24).
- Items: 1 Smart Toggle value line "one memory · 0.50 s" (contract 3.2 :359; EDIT-VALUES table::segments; re-pin chart/tests.rs:157; Tempo pin ui/src/flow_editor_window/tests.rs:945 -> "750 ms · press"). 2 merge LIBWIN WITH C-UI 42841a252, v3c 688980d6b (keep screens.rs _outside_owners, pass to shared_world::install), D-DRAG cdf18538d (v3b's osc_inputs line in its test literal), page note d0dda95de; keep pc-qt-trial's "stick_of deleted for the cut's first_end_stick"; then ddleft's branch. 3 fold the 14 fragment-only QML files into the map pages (test_program_map_covers_files) + C-UI's two guard reds (map coverage of flow_make_actions.js, FlowFileBoxes, FlowMakeFlows, FlowSaveAsFlow, GflowDrop; FlowSaveAsFlow.qml:209 Label with no width limit). 4 on_notice closes an open value only when its box goes or another profile opens (contract 2.3; fault). 5 W87 "..." -> "…" in action_library.js; the Action Library window keeps size and place (01's window rule; add a WindowPlacement if not). 6 when built: behaviour + E2E tests, old-code proofs, canvas test for a binding held at Mode.
- NOT now: TMP-1254 (needs the user's design call); J3 gate red on TMP-1243/TMP-1254 and test_spec_line on f2d3c36b8/788ddbbbd by design.
- Rules: lean rounds, files under 1,500 lines (tests 2,000), TMP-n rows, Spec: lines, no push. Result as a bundle (head + sha256).

## 2026-12-24 ~12:35 PM lead on docs1's LIST (taken under the user's 05:37 rule, extended 08:52 to Stage 2 side branches)
1. test_spec_line: add f2d3c36b8 and 788ddbbbd to _EXEMPT with their recorded Spec refs as the reason ("Spec: 16 S180, S184; 08 S120." for 788ddbbbd; STORE a957f1d41's rows for f2d3c36b8), on s2/batch via s2int (no history rewrite).
2. f66d418ab's "7 sentences": keep PF's 6 sentences at the Stage 2 merge; no repo note beyond the findings file.
3. EDIT-SHARED core's copied "not Found" sentences: one owner each, by s2int with the compiler at its merge pass (callers use the owner's constant).
4. converted_condition_run.rs: from KEPT_OLD_ON_PURPOSE to the OT-8 list (it goes with the converter); pcq at the docs merge on bf/stage1-c. todo.md:333 OT-8 otherwise as is.
5. 223ffee31 (Map: the 22 stale test tags): pcq takes it at the docs merge if its tags still match the merged tree; drop any tag a later commit already fixed.

## 2026-12-24 ~12:39 PM lead: guard reds (Q1 a, taken as recommended, Stage 2 side-branch rule)
One Sonnet writer fixes the 5 guard lines (FlowBoxesSettings.qml:232/:237, FlowLibraryPanel.qml:396/:421, FlowValueList.qml ScrollBar) the way :209 was fixed, fail-first + Sonnet check, in s2/batch. Also tst_binding_path_line and tst_treat_as_question: if old reds with a one-file cause, same writer; otherwise list them. FYI: the user plugged in VKB L and VKB R sticks for live checks.

## 2026-12-24 ~12:51 PM lead: H9/W1 order a)
Two bundles in comb's tested order: post-C 3 = H9 -1, -2; post-C 4 = W1 (with W2's two), H9 -3, -4-onC, marks-onC, W3..W3f, merge-fix. Send post-C 3 now. (Ordering only, same final tree; taken as recommended.)

## 2026-12-24 ~12:53 PM lead for s2v: a)
Fix it in EDIT-VALUES' table::segments (a Card value's label joins the line only when contract 3.2's "shows" column names it; :158 stays "Cubic Spline"), then check every kind's line against its 3.2 row, fix only what the same rule covers and list the rest; fail-first + Sonnet check. (Gap vs the approved contract: code follows the contract; taken as recommended, Stage 2 side-branch rule.)

## 2026-12-24 ~1:00 PM lead: BindingPathLine (Q1 a, taken as recommended)
One Sonnet writer moves BindingPathLine.qml's nested Loader assignments into Loader.setSource(url, {initial properties}), fail-first + Sonnet check, in s2/batch. BindingPathLine.qml is also in Stage 1 (pf/trial2): if the cause is in Stage 1 code too, tell the lead (it puts the fix on Stage 1). Add "never fall through a refused claim" to the briefs (done 12:59).

## 2026-12-24 ~1:04 PM lead: BindingPathLine a)
Accept Stage 1's Qt.binding method; s2int takes 4e61bd5c8 (blob 0809c9d8... identical to post-C 1's, which stands in for the check). Taken as recommended. HEADS-UP, not to start: the user (~1:25 PM per the lead) wants, in Stage 2, the Mode box's right-click menu to turn it into a central box (a change to the approved automatic D-6); the lead settles details with the user when Stage 2 merges and sends it as a job then.

## 2026-12-24 ~1:24 PM lead for s2v: a)
Fix both causes so every box line matches its contract 3.2 row (lead words + 3.2's decimals in the one number reader and those kinds' declarations; Condition word order and the 0-tests label), fail-first, the chart test run to its end, Sonnet check (code follows the approved contract; taken as recommended). The VM clean-up question is with the user; keep holding the deletion.

## 2026-12-24 ~1:25 PM the user (relayed by the lead): VM clean-up option a)
The user answered "yes" (the lead's time ~14:40) to option a): delete the compiled output (debug/ and release/ inside the CACHEDIR.TAG target folders only) of the four finished jobs D:\target-s2-libwin, D:\target-b13, D:\target-s2-ddrag, D:\target-s2-pagenote (~48 GB), each after checking nothing wrote to it in the last 15 min. No clones, bundles, findings, logs, patches or deploy folders.

## 2026-12-24 ~1:28 PM lead: action_guard base red (Q1 a, taken as recommended)
One Sonnet writer gives each of the 3 controls (FlowBoxesSettings.qml:280/:287 CheckBoxes, FlowValueList.qml:303 MouseArea) the action id it already runs, or a noAction reason where it only moves focus/hovers; fail-first on the guard, Sonnet check, new ids in action_ids.txt; stop and list any control that runs something with no declared action.

## 2026-12-24 ~1:37 PM lead: trial 8/9 plan + merge-preview prep job
The user (lead's time ~15:10): "lets see if the current build fixes what we needed it to, if so, and all things for stage 1 is ok, lets move to stage 2. so we can test the full product." Trial 8 = pf9/batch 2db3f8cb0 (= pf/trial2 0344280f8 + the PC fix round, 19 branches) building/checked on the PC; trial 9 = remaining Stage 1 fixes (GATES-MOVE, LIGHTS2, Library drag fix) + the Stage 2 batch, if Stage 1 checks out. Prep job (approved by those words; preview only, nothing merged): preview s2/batch (with s2int's merges) and post-C 4 onto pf9/batch 2db3f8cb0 (src/from-pc-pf9-batch-2db3f8cb0.bundle, sha256 d705a60c077f224d1f20e3851b1c5b684eaa54e3b99696dd7b533e0ccfe78532; prereqs f14f81f0e, 5ee6245ef); list conflicting files and which side each program-code hunk needs -> findings/s2-onto-pf9-batch-preview.md. Don't send work to the PC's branches.

## 2026-12-24 ~1:47 PM lead for s2v follow-up
Q1 a) accept: 3.2's decimals and lead words on the box LINE only (table::on_the_line); the forms keep their own step/range/decimals as 3.2 says ("my wording was wrong to name the declarations"). Q2 a) keep both ("1 step"; a Condition with no tests has no line). Axis Sensitivity "Center · 0": fine. s2int may take 3673e5c00.

## 2026-12-24 ~1:48 PM lead: approved work for the free room
1) NOW: early compile + test of GATES-MOVE's unbuilt code: src/from-pc-pf9-lights-c06d2e475.bundle (pf9/lights c06d2e475 = pf9/batch 2db3f8cb0 + pf9/gates: every chart item movable with stored places, the free control box; 13 new tests never compiled), sha256 1adf17df7734b35daf572a54cba4ac7e4420264aef9b4524ad3dd0f51a82c077; prereqs f14f81f0e + 5ee6245ef. fmt --check, clippy -D warnings no-feature workspace (+ ui qt_base / app qt if the VM has room), cargo test core, actions, ui no-Qt at least. Report compile errors file:line and failing tests by name; fixes as a bundle on c06d2e475, branch box/lights-compile; no behaviour fixes, only compile/lint and tests wrong per their commit. APPROVAL: the user, 2026-12-23: "after the build, I want you to install it on my pc and do a full check on each function ... make a list and fix the issues. then repeat." (FIX-LIST 43, 47). 3 GATES-MOVE follow-ups come later.
2) b) maxis's behaviour run when the VM is quiet. 3) a) core/actions fix jobs from trial 8's check loop as they come.

## 2026-12-24 ~1:49 PM lead on the pf9 preview
1. a) s2's own Pause column after Claim (16 S75, closes BF-W1-7) + the PC's one-line note in the row band, setWords and gate legs, no Pause chip; drop the two chip tests, fix wordsWidth/lastGateOut as the report says. 3. ONE copy of the F8 constant (pf9's error.rs); replaced-characters push takes kind Repaired (as 08:08). 2. HOLD: gate legs vs central gates depends on a user decision (Mode box right-click -> central box vs D-6 automatic; GATES-MOVE makes every gate movable). The mechanical breaks (TOPICS 13, load_warnings LoadWarning, _boxPoint into flow_insert_actions.js, Help takes the PC side) are fine as listed.

## 2026-12-24 ~1:55 PM lead on post-C 4 (taken as recommended, Stage 1 rule)
Q1 a) merge-only .gitattributes line `native/crates/core/src/history/testdata/** -text` + re-checkout, in post-C 4. Q2 a) two ALLOWED entries in test_one_safe_save.py with reasons (recovery.rs:82 set-aside rename never replaces a file; tests_damaged.rs:91 a test's own temp file), in post-C 4. Then bundle post-C 4 (head + sha256); it merges into the PC's line after trial 8's install check.

## 2026-12-24 ~1:57 PM lead: post-C 4 Q2 follow-up a) + the user's new rule
Q2 a) move recovery.rs from MOVED to KEEP_MARKERS with its ALLOWED entry ("the R2 set-aside rename never replaces a file"), plus tests_damaged.rs's ALLOWED entry (taken as recommended inside the approved post-C queue; listed for the user).
THE USER (~16:00 by the lead's clock, relayed): "always plan with me first before taking actions". Any NEW change (not a question inside already-approved work) goes to the lead as a plan for the user before anyone writes it.

## 2026-12-24 ~2:04 PM lead: rest of the post-C queue
PF8: every pf8 round is already inside pf/trial2 (0344280f8), nothing more to take. Go: batch 13 (as placed), the V2 batch, c-plugflake, and the docs merge (docs-pass-1, the map fragments, the OT-8 list move, 223ffee31's tags) on bf/stage1-c = the approved one docs pass. New-change rule stands.

## 2026-12-24 ~2:10 PM lead: GATES-MOVE compile ownership
The PC owns the compile/lint fixing of the GATES-MOVE line (pf9/gatesfix = c32526110 (pf9/lights + follow-up 990b03ac1) + pf9/libdrag). The box sends any compile fix lightsc already made as a patch (box/lights-compile) and lightsc runs only cargo test for gremlin_core and gremlin_actions on c06d2e475 (failures by name), no fixes.

## 2026-12-24 ~2:11 PM lead: work answers + NEW job (Stage 2 central box opt-in)
- a) fix jobs as they come (none open now); b) not needed (the PC owns GATES-MOVE's compile); c) not needed (the PC ran trial 8's Rust lines: RUST8 7 fails, BUILD-FIX2 fixing); d) maxis when quiet.
- NEW approved job on s2/batch (the box owns it): the central box becomes OPT-IN. The user, 2026-12-24 (PC clock ~13:45), answered "make a central box only when I choose it" to: "Gates stay one per path, as in Stage 1, and can be moved. Right-clicking a Mode or Claim gate offers Make a Central Box, which joins every path in that lane that passes the same gate. Right-clicking the central box offers Split into Gates, which puts them back. Your choice is saved with the profile's layout, and nothing combines on its own." (record claude/plans/2026-12-24-questions-1540-central-box.md, mem/tools).
- The lead's shape: D-6's automatic grouping goes; the central box is drawn only for a (mode, gate kind) the user joined; saved in the profile as an additive layout element (mode, gate kind, the central box's x/y); Split removes it; one Undo step each; declared action ids (e.g. flowEditor.gate.joinCentral {start, gate} / flowEditor.central.split {central}) in action_ids.txt; right-click rows in the gate's and the central box's menus; tests that fail on the old automatic code. The central box gets a movable x/y in the same element; nothing else built around world places (WORLD-CORE / GATES-MOVE on the PC; the merge reconciles). Report gives the changed central-box spec statements' wording. Anything the behaviour doesn't settle comes back as a question for the user. Opus (new design) with a check.

## 2026-12-24 ~2:14 PM the user (relayed by the lead): "this is discussion, I never told you to stop what you were doing" (and asks why headroom wasn't used)
1) ctl: don't wait for a plan approval (the behaviour is approved); code now; decide small details and record them; only a choice that changes what the user sees beyond the approved behaviour comes back as a question, while coding the rest.
2) NEW approved job (the user: "lets move to stage 2. so we can test the full product"): the real Stage 2 merge onto the PC's Stage 1 line, box branch box/trial9-merge: on src/from-pc-pf9-batch-e4b1c5eb3.bundle (pf9/batch e4b1c5eb3 = 2db3f8cb0 + BUILD-FIX2, compile-clean, QML 36/36) merge post-C 4 f6b7d0171 (own resolutions per the preview; the PC merges post-C 4 onto pf/trial2 too, compare later), then s2/batch at its current head with s2int's fixes, per findings/s2-onto-pf9-batch-preview.md (Pause a, F8 one constant + Repaired, TOPICS 13, _boxPoint into flow_insert_actions.js, Help = PC side; gate legs: per-path gates stay, central box opt-in via ctl's branch merged last). Compile (no-Qt on the box, Qt lines on the VM), fix merge-caused compile errors only, core/actions/ui tests, reds by name. Bundle (head + sha256) when it compiles. The PC's later Stage 1 branches merge on top at trial 9.

## 2026-12-24 ~2:15 PM lead: lightsc
lightsc's findings went to the PC's BUILD-FIX3 (GATES-MOVE compile on pf9/gatesfix, with BUILD-FIX2; trace_response and device_class reds already covered: setup.rs uses DeviceKind::fixed_id()). Drop lightsc's branch. Its VM clone D:\src\lights and D:\target-lights: ask the lead first before any deletion.

## 2026-12-24 ~2:17 PM lead for ctl
The central box x/y is a WORLD point (one plane for the whole canvas, origin the top-left of the first band), not lane-relative: the user approved the world canvas on the PC (D-16-WORLD-CANVAS; claude/plans/2026-12-24-questions-1615-world-canvas.md). The rest of ctl's details are fine. Pause question with the user; ctl codes a) meanwhile.

## 2026-12-24 ~2:18 PM the user (relayed by the lead), central box Pause
"yes, add the Pause central box after the Claim box" (option a): while paused, a joined Claim central box gets a Pause central box right after it for the same paths; paths not in a central box keep their own Pause gate. Quote it in ctl's commit and spec wording.

## 2026-12-24 ~2:18 PM the user (relayed by the lead; PC clock ~14:25): VM clean-up 2 + a STANDING rule
"a": delete the compiled output (debug/ and release/ inside CACHEDIR.TAG target folders only) of D:\target-s2-ddleft, D:\target-s2b-s2v, D:\target-s2b-s2n, D:\target-lights, D:\target-s2b-s2g, each after its 15-minute no-write check. STANDING: "when the VM disk is low, the box may delete the build output of jobs that are finished and merged or dropped (only that output, after its 15-minute check) and tell me afterwards, without asking you each time." Never clones, bundles, findings, logs, patches or deploy folders; never a folder in use. Tell the lead what was deleted and the free space each time.

## 2026-12-24 ~2:20 PM the user CHANGED the clean-up rule (relayed by the lead; PC clock ~14:30, answer "a")
Before deleting any build output under the low-disk rule, send the LEAD the list (folder, size, job, last write) and wait for its answer; the lead checks that no planned run, merge or test still needs it and answers at once; then delete and report. The box no longer deletes on its own. The user is told afterwards, not asked. Replaces the 14:25 wording. D:\target-lights goes on the next list, not before.

## 2026-12-24 ~2:25 PM lead on item 6
Q1 "old-code proofs" = the batch-builder rule (CLAUDE.md working standard 5): every NEW test added in s2/batch (03afaadcb..2e24e2d6e) that still COMPILES on the pre-merge code is run against that pre-merge commit (the base it was written on) under a hard time limit and must FAIL there (a hang past the limit counts); list each test fails/passes/doesn't-compile on the old code. Q2 b) leave it; if the gates contract has a statement about a binding that stops at its Mode gate (not the active mode) and no test pins it, write that one QML case; otherwise skip and say so.

## 2026-12-24 ~2:30 PM lead on post-C 5 (taken as recommended, inside the approved post-C queue)
Q1 a) both W1 F6 paths into KEPT_OLD_ON_PURPOSE with the reason "W1 F6: a new-layout file that says version 14-16, on purpose". Q2 a) regenerate test/test_times.json with test/run_tests.py's own writer, checking the command and diff size first. Then bundle post-C 5.

## 2026-12-24 ~2:31 PM lead on the trial 9 missing-mode mark (tm9 Q3)
c) the root fix at the owner: is_unreadable (health::boxes / validity.rs:233 settings_unreadable) must not count a Condition (or Change Mode) that names a missing mode as unreadable: a missing mode is its own reason (the spec decides the message, S196/S197; is_unreadable is shared with the PC's HEALTH T7.52). Tests fail on the merged code: s2's a_test_of_a_missing_mode_is_marked_red passes with the missing-mode sentence; a missing-mode Condition is not in Health's unreadable list but under its missing mode; a truly unreadable box still marked. chart.rs order otherwise kept. The two test-only renumberings: fine.

## 2026-12-24 ~2:31 PM lead on test_times (post-C 5)
b) pcq adds only the 24 missing entries, timed by run_tests.py's own measure from its VM unit log, in post-C 5, commit line "VM times; the whole file is refreshed from CI at the final push". (a) can't work: no push or CI run since these files were added. Then bundle post-C 5.

## 2026-12-24 ~2:34 PM lead: trial 9 missing-mode red (after the correction)
b) the test-only fixture fix (logical-operator on s2's mode_test fixture) plus the two guard tests (a missing-mode Condition with an operator is not in Health's unreadable list and shows the missing-mode sentence; a truly unreadable box is still marked). No program change. Replaces the earlier (c).

## 2026-12-24 ~2:40 PM lead: trial 9
Base reds: review/pf9-batch-reds-e4b1c5eb3.md (one red, profile_qml warnings, OLD; app qt 1798/0; QML 36/36). The PC runs box/trial9-merge 2d460a1f1's ui qt_base + app qt lines and the QML runner (j3b) -> review/t9base-qt-reds-2d460a1f1.md; tm9 drops its VM Qt lines. The PC merges its Stage 1 pieces (gatesfix, lightsa, canvasb, worldview) onto 2d460a1f1 as pf9/trial9; ctl's central-box branch and WORLD-CORE's pf9/world go in after that.

## 2026-12-24 ~2:42 PM lead: s2/batch behaviour reds
a) list every red by name with its first error in findings/s2-batch-box.md; the real Stage 2 behaviour check is the PC's behaviour suite on the merged pf9/trial9 build (batch 13's fixtures + the maxis fix), sorted FIXED/STILL/NEW there. No base build.

## 2026-12-24 ~2:47 PM lead: free room
a) fix jobs as they come (first maybe ui backends::history a_flush_beside_a_busy_writer_takes_turns_and_writes_everything_queued, red once on 2d460a1f1 under load; 3 solo reruns on the PC first). b) yes: the post-C 5 behaviour suite on a new D:\deploy-c5 once pcq bundles it (confirm the OSC old-layout reds are gone). c) coming: when MERGE9 makes pf9/trial9 compile-clean, src/pc-trial9.bundle; the box VM runs ui qt_base + app qt test lines + QML on it while the PC does the release build and behaviour suite. ctl: the central-box place is a world point; it goes in after pf9/world (flow_layout.rs conflicts between WORLD-CORE and the gates line).

## 2026-12-24 ~2:52 PM lead: 3 fix jobs on box/trial9-merge (from review/t9base-qt-reds-2d460a1f1.md)
(1) app library_owners every_call_gives_the_saved_answer_and_leaves_the_saved_files (tests.rs:569, call 103 plan_copy: outputs carry "inUse": 0, the saved answer lacks it): find which side added inUse; update the saved answer at its owner, or fix the code if inUse shouldn't be there by its spec. (2) app shell::profile_calls a_refused_run_ends_the_call_at_once (tests.rs:325: expected a refusal, got {"run":"running"}): trace which merged change stopped the refusal; check the spec before choosing test vs code. (3) QML tst_flow_lane_words.qml 12/1 (rerun alone for the case name). Each a writer + Sonnet check, bundled when done. Ask the lead if a fix would change behaviour.

## 2026-12-24 ~3:01 PM lead: fix jobs from the trial 8b check (FIX-LIST 59, 61, 65, 66)
The user's words: "you run the tests" and "make a list and fix the issues. then repeat." Evidence review/trial8b-check/ (RESULTS8B-*.md, FIX-LIST.md). On box/trial9-merge 2d460a1f1, one writer + a Sonnet check, bundled with t9fix or apart. 59: a control box's Move Earlier/Later stay enabled at the ends and answer ran:true with no change (connections are right, greyed "It is already the first connection."), 16 S21. 61: health.list's fix text is shorter than the Health Why's (the Why's two paragraphs are the spec, N14/N16), 01 S270-S271. 65: "vJoy 9 is not Found." capital F: find the owner; glossary + 01 S270. 66: outputs.held lists keys and mouse only; 13 S77 says vJoy buttons too. Check spec rows first; if a fix would change a spec statement, stop and send lettered options.

## 2026-12-24 ~3:11 PM lead: VM clean-up 3 OK
Delete only debug/ and release/ of D:\target-s2b-int, D:\target-tm9, D:\target-lights; nothing planned needs them warm. Keep D:\deploy-s2b. The trial 9 Qt run (pc-trial9.bundle, later) reuses D:\target-t9fix once t9fix ends. Send the freed size.

## 2026-12-24 ~3:23 PM lead: NEW approved writer job GRID (step 2 of the user's no-bands plan)
The user (PC clock): ~15:45 "I would like to inherit the mappijng editor snap and grids and use that for alignment, with no bands."; ~15:55 "lets add them all" (ruler guides and "new items land on the grid" included); ~15:58 and ~16:28 "approved as recommended". Earlier (world view): "no make a copy as the editor has a very high chance of being modified. I dont want to be bound by a design." So a COPY, not shared code.
Base src/pc-t9world.bundle (2d460a1f1..pf9/t9world, head b6fdda40e, sha256 347e646d8dde1153625f0ab7237d8da0e34b31fdcae0ec5066c238595950b3d0). Contract review/NOBANDS-CONTRACT.md section 4 + LEAD ADDENDUM + ANSWERS; picture review/mock-1-no-bands-grid-tag.png.
Scope: qml/flow_snap.js (copied/trimmed from rig_snap.js), FlowGrid.qml, FlowGuides.qml (from RigGuides.qml); View > Grid > Show Grid (Ctrl+'), Size; Snap to Grid (Ctrl+Shift+'); Snap to Entities (Ctrl+Shift+;) with guide lines while dragging; Ctrl held turns snapping off (07 S142). Ruler guides (drag out, move, drag back to delete; boxes snap; saved with the layout; a guide move is an Undo step and History skips it, answer 16; storage in a new core file). Grid settings program-wide, default size 8. Drops/new items land on the grid with Snap on. Declared actions (flow_actions.js the one owner), spec 16 statements with the user's words and tag D-16-NO-BANDS, Help, map fragment, fail-first tests. Shared files (FlowCanvas.qml, flow_drag.js, core layout; FRAMES on the save format) only as small marked hooks, listed. Bundle src/box-grid.bundle; one writer + a Sonnet check.

## 2026-12-24 ~3:24 PM lead on post-C 6 goldens
a) pcq traces each of the three golden reds to its approved rule (V1 C1 96c34a6f9: library_owners call 107, pack_owners; V2/V2d renumber 2975a5a78/80059e612: osc_layout walk_3 step 58); if the new output is exactly that rule's effect, regenerate only those leaves per U1 a); each commit lists every changed value with the rule and spec row; any unexplained value: stop and report. Then bundle post-C 6. The box's three settlements (dead_code allow, split tags, V3 KEPT_OLD) are fine.

## 2026-12-24 ~3:28 PM lead: two jobs for the idle slots
(1) OCP-FIX: old-code proofs for the trial 8b fix round (the user: "make a list and fix the issues. then repeat."). src/pc-fixchk.bundle (2d460a1f1..pf9/fixchk, head 6d924441d, sha256 121c2259609c4a9b693a899e981a4acce86e68f6c0e2dac54fa3bda23eb43280; pf9/f57 88ea6c388, pf9/fchart 3dc025d71, pf9/fpages e5f6541b5, parent 4a437d080). Prove on 4a437d080 each new test FAILS (actions map_to_vjoy overlapping_presses...; the three F57 says without probe taps; ui chart::tests_unknown::an_unknown_kind_box_carries_the_cant_run_mark; ui gg4g_qml_tests::a_change_mode_box_names_its_missing_mode_in_its_settings; QML tst_flow_canvas_view x2, tst_flow_chart_marks, tst_shared_pieces on the VM) -> review/ocp-fixround.md, FAILS-ON-OLD / PASSES-ON-OLD with the failure line.
(2) Heads-up: the no-bands RUST CORE part (NOBANDS-CONTRACT sections 1-3 and 5: core flow_layout.rs, arrange.rs, arrival.rs, profile_model, ui chart.rs JSON) will likely come to the box after the PC's world merge; don't start before the base bundle.

## 2026-12-24 ~3:32 PM the user (relayed by the lead; PC clock ~15:33): "approved as recommended" on f8b's three
61 a): health.list loop fix = the Why panel's two sentences (loops::panel(), 01 S271), one owner; 13 S74's quote changes, tagged [changed 2026-12-24, user: "approved as recommended" (loop fix text a)]. 65 a): no change (glossary's capital "Found"); not a fault, close it. 59 the lead's restated a): at the ends BOTH the control box's Move Earlier/Later and the connection's stay in the menu, greyed, reason as the tip (shownOff), per 07 S135; words "It is already the first binding." / "It is already the last binding." plus the connection's existing ones; one owner bindingMoveReason in edits.rs; move_binding refuses at the ends; 16 S21 gets the words, tagged [changed 2026-12-24, user: "approved as recommended" (Move Earlier/Later at the ends a)]. Fail-first for both rows. Sonnet check; re-bundle box-f8b with 59, 61, 66.

## 2026-12-24 ~3:38 PM lead on post-C 6 goldens
Q1 a): bundle post-C 6 now with the goldens red and listed; pcq regenerates C (osc walk_3, exactly V2) capturing steps 59-99 and listing values; a new helper diagnoses the swap path (calls 117, 120) against C1 (does a swap carry/merge claims; is the all-empty Twin claim right under "an import that brings nothing adds none") -> a code fix with a fail-first test or the golden change; a code fault is a fix-list item. Q2 a) on condition (the helper checks first): the saved setups really carry the claim (applying one brings it back) AND the spec says a saved item's holds = "the parts it carries" (find the row); both hold -> regenerate B's leaves and list them; else b) a fault the helper fixes with the swap.

## 2026-12-24 ~3:41 PM the user (relayed by the lead; PC clock ~15:45) on GRID: "thats fine, just makeing sure we were talking the same thing. approved as recommended"
Q1 a) "Add Guide", "Move Guide", "Delete Guide". Q2 a) the Mapping Editor's defaults (Show Grid, Snap to Grid, Snap to Entities on, size 8; new items land on the grid from the start). Q3 (the lead's 22) a) also Show Guides (Ctrl+;, program-wide) and Clear Guides (one Undo step "Clear Guides"); check Ctrl+; is free. Spec 16 tag [changed 2026-12-24, user: "approved as recommended" (grid questions 20-22), D-16-NO-BANDS]. The two control-API refusals go on the lead's words list.

## 2026-12-24 ~3:47 PM lead: Stage 2 behaviour reds fix job
The user: "lets move to stage 2. so we can test the full product." and "make a list and fix the issues. then repeat." review/t9-behaviour-reds.md (the PC's behaviour suite on pf9/fixchk: 337 passed, 9 failed, 13 errors; vs the box's 55: FIXED 33, STILL 22, NEW 0). central_gates x6: confirm green on s2/central-optin's deploy. The other 16 (edit_in_place x9, make_flows x4, action_library x2, library_panel x1): per spec row, wrong test -> fix at its owner; wrong program -> fail-first fix at the owner; a spec-statement change -> lettered options. They reproduce on D:\deploy-s2b. Bundle src/box-s2beh.bundle.

## 2026-12-24 ~3:49 PM lead: post-C 7 map fragments a)
The tool lives on the PC's mem/tools (0112b1c18); copies in review/map-fragment-tool/ (apply_map_fragments.py a9425b36..., test_map_fragments.py, fragments/README.md). pcq adds the tool + test to bf/stage1-c in one commit ("Tools: the map fragment tool and its guard, from mem/tools 0112b1c18"), runs the guard, applies the 23 fragments with the tool, lists every entry, the tool deletes the fragment files. The two done items (osc golden, c-plugflake) fine.

## 2026-12-24 ~3:52 PM lead: map tool + the 7 fragments
(1) review/map-fragment-tool/count_s_q.py added (mem/tools 0112b1c18, sha256 88af76dcfd8ffdfab17a009aa67b1233fe8130bb53595400e493b6bed741d4a5, 174 lines), in the same tools commit. (2) Q1 a): drop the blank line in the 3 files; delete the 2 duplicate fragment files (V3, W3); run the tool on the rest; copy the 2 section-8 blocks verbatim into review/section8-blocks.md and leave them in their fragments (the lead applies them under change control if they carry the user's approval tag).

## 2026-12-24 ~3:54 PM the user (relayed by the lead; PC clock ~15:56): "approved as recommended" to the lead's question 23
"add one argument type, "value" (text, a number, true or false, or an object), use it for the two set-value commands, and list both "object" and "value" in 13 S121". _typeOk gains "value"; box.value.set and boxes.set declare to as "value"; 13 S121 list "(string, int, number, bool, choice, object, value)" tagged [changed 2026-12-24, user: "approved as recommended" (question 23 a), D-13-ARG-VALUE]; regenerate control-api-help.json and the reference; fail-first tests.

## 2026-12-24 ~3:58 PM lead: qflake (test-only)
Fix the race in the test helper fill_input_queue (shell::profile_calls::tests::a_refused_run_ends_the_call_at_once fails under load): the helper waits for its own condition, not a timing; prove with t9fix's probe (fails on old, passes on new) + a few loaded runs; one Sonnet check; bundle src/box-qflake.bundle on box/trial9-merge. The user: "make a list and fix the issues. then repeat." No-bands Rust core still coming (the PC's WAPPLY running).

## 2026-12-24 ~4:02 PM lead: old-code proofs accepted (the hang counts; 9 guards/pins fine) + pinfix (test-only)
actions every_declared_number_is_dumped_for_the_form_pin writes its own dump then compares: make it compare the registry with the COMMITTED pin file; regenerating the pin is a separate explicit step like the repo's other goldens; prove it fails on old code where a number is missing from the pin; one Sonnet check; bundle with box-qflake if open, else src/box-pinfix.bundle on s2/batch. Under "make a list and fix the issues. then repeat."

## 2026-12-24 ~4:09 PM lead
(1) ctlbeh: fix the fixture (add <macro-default-delay>); NO change to the reader (every written profile has it; the spec and expected.json pin the refusal; unreleased, no legacy). (2) No-bands Rust core: base = pf9/t9world after WAPPLY + pf9/world2, with contract sections 1-3 and 5 split out, expected within ~15-20 min (the lead's estimate). Fill-in (only if a helper is truly idle): the docs-pass nits in SPEC-PENDING (13 S77 [test:] list; box_values_dump.rs:71-72 comment).

## 2026-12-24 ~4:14 PM lead: timing correction
The no-bands base = pf9/t9 after FINAL-A (the PC's final trial 9 assembly part A: int9, the box's t9fix and pinfix, world, world2, the box's central-box opt-in; the central box becomes a world point with no per-path item for a joined gate), ~45-75 min (the lead's estimate); pc-t9.bundle when checked. Meanwhile a read-only prep: NOBANDS-CONTRACT sections 1-3 and 5 vs the ctl code -> review/nobands-ctl-notes.md. No code.

## 2026-12-24 ~4:17 PM lead: central-box end-to-end fault
a) FINAL-A goes on with 63bc19484 (running work isn't stopped); the fix comes as a follow-up delta on s2/central-optin with a fail-first test at the program level (model document -> chart JSON -> QML); base 63bc19484, local to the central-box files (the PC merges with rerere). FINAL-A also makes ctl's origin a plain world point and drops per-path items for joined gates. ctlbeh's c4a38d726 is fetched.

## 2026-12-24 ~4:23 PM lead: GLOSS (approved)
The user ~4:08 PM "approved as recommended" (question 30: approve WORDS-T9 as written, into the glossary at the next spec pass). The box writes the glossary rows from review/WORDS-T9.md into claude/glossary.md on box/gloss off 2d460a1f1 (labelled frame on first use; leave out the log-only "changed since"; keep the unknown-kind note); guard tests; Sonnet check; src/box-gloss.bundle.

## 2026-12-24 ~4:27 PM lead: three answers
(1) GLOSS: lead asked "All Modes" for Show Only a Mode's off row; WORDS-T9 q4 a (approved "as recommended") says "Show All Modes" -> held, lettered options sent. The 9 left-out rows and the unknown-kind note as row 37 are fine. (2) Fix the ctl check's two nits (assert no Pause gate before Pause; correct the FlowEditor::live doc comment). (3) A Pause/Resume/mode switch during a Run must show in the chart AT ONCE: a fix job (spec rows first; fail-first chart_json test; the fix at Rules::live; behaviour re-run without the press workaround; bundle on s2/central-optin) -> ctl.

## 2026-12-24 ~4:29 PM lead: GLOSS -> c)
The user ~16:31 PC clock: "approved as recommended" to question 32 (a: "All Modes"). The glossary row says All Modes: box-gloss 39df22cb1 (6f9e3aa9...).

## 2026-12-24 ~4:30 PM lead: section-8 clauses
The lead agreed the pages lack them. Apply now (user-tagged): 13 S69 without_unfinished (answer 2 a, the 07:45 list) and 16 S314 Chain clause (question 11 a) to section 8, word for word, post-C 8; delete pf8-convert.md; keep pf8-apisave.md with S20/S61 only until the lead sends the user's answer on those (lead's call, being shown to the user) -> pcq.

## 2026-12-24 ~4:30 PM lead: 13 S20/S61 approved
The user ~16:36 PC clock "approved as recommended" to question 33 (a: approve both as written). Applied with S69/S314 in post-C 8; the tags read [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11]; pf8-apisave.md deleted -> pcq.

## 2026-12-24 ~4:32 PM lead: the no-bands RUST CORE job (approved)
The user ~14:45 (inherit the mapping editor snap and grids, no bands) + "approved as recommended" to questions 7-8, 13-17, 2a/3a; record review/NOBANDS-CONTRACT.md (all, ADDENDUM 1-3, ANSWERS; ADDENDUM 3 decides nobands-ctl-notes all a). Base pc-t9.bundle pf9/t9-nbbase d30865f7a (a3501818...). Box Rust only (contract 1-3, 5); the chart JSON shape first (doc comment + review/nobands-json.md); page 16 section 8 from SPEC-DRAFTS-T9 Part 1; one writer + an Opus check -> src/box-nobands-core.bundle. -> nbcore (Opus). Also f8b: add the 2 test tags + fix the citation (lead: yes).

## 2026-12-24 ~4:35 PM lead: nbcore Q1 -> a
flowEditor.grid.snap {on, size}: QML sends it on open and on every change; the window backend keeps it in memory, never saved; core next_row / arrival_shift take Option<i32> and round UP (snap_up in flow_layout); 13 S169 id list tag [changed 2026-12-24, lead: follows the user's approved "new items land on the grid" (the extras, "lets add them all")]; the contract's "never sent to Rust" changed (answer 16's "program-wide, not marking the profile changed" holds). The grid writer sends it from its QML.

## 2026-12-24 ~4:39 PM lead: two approved jobs
(1) OCP-T9: old-code proofs for WORLD-CORE (on c32526110), WORLD2 arrival (8c688a1c9), WAPPLY 2 tests (0fb74c9a2), F57B 2 tests (88ea6c388), FRAMES core/ui/QML (bd0497978; compile failure accepted) from pc-t9 + pc-frames (918c1ba89, a49a8d2a...) -> review/ocp-t9.md -> ocpt9. (2) Read-only accuracy pass on review/TRIAL9-WHAT-TO-CHECK.md group G + the box branches' lines -> review/trial9-check-list-review.md -> t9list.

## 2026-12-24 ~4:53 PM lead: libflake -> a (FIX-LIST 68)
A shipped-program fault; the fix restores the rule the test pins (a Library change lands on one profile whole), under "make a list and fix the issues. then repeat."; no new behaviour, no user question. apply_open checks inside its own open.with that the open profile is still at path, else apply_saved(path); fail-first core test with a fake OpenProfile; box/libflake off 2d460a1f1; Sonnet check; src/box-libflake.bundle -> t9fix.

## 2026-12-24 ~4:58 PM lead: e2e behaviour tests (approved test work)
Four files in test/behaviour/, the style of test_flow_central_gates.py, written now from the spec and contracts, with NOT YET MERGED / NOT YET BUILT marks: test_flow_frames.py (pc-frames), test_flow_grid.py (box/grid), test_flow_no_bands.py (nobands-json.md), test_flow_mode_filter.py (MODEFILTER-CONTRACT, NOT YET BUILT). Off 2d460a1f1; one Sonnet check; src/box-e2e.bundle -> e2e-frames/grid/nobands/modefilter (Sonnet).

## 2026-12-24 ~5:01 PM lead: question 35 a (the user ~17:03 PC clock "approved as recommended")
window.read on the Binding Flow Editor answers a top-level flowEditor key with the chart JSON (one owner, read-only, that window only); 13 S42 sentence tagged [changed 2026-12-24, user: "approved as recommended" (question 35 a), D-13-FLOW-READ]; help JSON + reference; fail-first; closes FRAMES-API-READ; Sonnet check; src/box-flowread.bundle off d30865f7a -> flowread. The e2e tests read through chart(ui, title) = window.read(title)["flowEditor"], NOT YET BUILT.

## 2026-12-24 ~5:03 PM lead: FINAL-A done (pf9/t9 d97ff1e4c) + 3 items + flowread b
nbcore: 13 S171 rewrite + S125 cut (3a; tag [changed 2026-12-24, lead: follows the user's answer 3a]); box.move x help; arrival_shift callers (wires.rs:452, data_calls/profile.rs:322) pass drawn heights + fail-first. ctl: box.move refuses a hidden joined gate ("That gate is part of a central box.", new sentence -> words round) + guard test. flowread -> b: leave FRAMES-API-READ open (the PC's wiring merge closes it); no conditional test. Asked the lead for the d97ff1e4c bundle.

## 2026-12-24 ~5:04 PM the user ~17:07 PC clock: questions 36 a and 37 a ("approved as recommended")
36 a: the Swap autosave Make Active and Restore Import skip arrival_shifts (by the autosave's own kind/flag); 16 S97 + 10 S87 tagged [changed 2026-12-24, user: "approved as recommended" (question 36 a), D-16-WORLD-CANVAS] -> nbcore. 37 a: a central box is selectable like any box (click, area select, Align; Delete = Split into Gates); 16 S72 tagged [changed 2026-12-24, user: "approved as recommended" (question 37 a); earlier "I want all boxes to be movable and selectable."]; small QML -> ctl.

## 2026-12-24 ~5:07 PM lead: Pause-at-once follow-up -> a
A follow-up commit on s2/central-optin: Run pressed while paused calls run_changed (fail-first); a Rust test of on_activity_changed -> run_changed; a drop-based unwatch guard for SINKS -> ctl (after the gatemove refusal, before 37 a).

## 2026-12-24 ~5:11 PM lead: no new job now; next = mode filter Rust
The PC's clean re-run of pf9/t9b: plugin_elite all pass (the 64 were two runs sharing a folder). Reds left: restore_import + library_store x2 (nbcore 36 a), tests_central_optin guard (3175fc1a2), old profile_qml. Next box job once nbcore lands: Show Only a Mode's Rust (MODEFILTER-CONTRACT section 5: ui chart dim/modeFocus, ui model mode_focus/set_mode_focus/prune); the PC writes the QML. Hold a helper for it.

## 2026-12-24 ~5:16 PM lead: VM disk -> a (clear target-c)
Post-C 9 is the last bf/stage1-c batch, so target-c isn't needed warm. Cleared: D: 17.8 -> 59.7 GB. flowread + s2beh stay on the VM (warm trees; the lead agreed, no bundles).

## 2026-12-24 ~5:17 PM lead: tst_flow_setup_panel -> a
A box helper, test-only, off 2d460a1f1, under "make a list and fix the issues. then repeat.": end the case with no animation running (tryVerify on its running flag, bounded, or stop it in cleanup()); no sleeps; fail-first with FlowGuides.qml present (3/3 red then green), plus 5 runs as merged; keep FlowGuides.qml; Sonnet check; src/box-panelflake.bundle -> panelflake.

## 2026-12-24 ~5:21 PM lead: mode filter Rust (queued for after nbcore)
MODEFILTER-CONTRACT 1-3 + 5 "ui chart"/"ui model": chart dim + modeFocus; FlowEditor qproperty modeFocus + setModeFocus(mode) ("" = All Modes; unknown -> {"error": "No mode <name>.", "code": "not_found"}); mode_focus beside follow; refresh clears a lost mode; the selection is pruned. Not flow_actions.js / section 8 (the PC's MODEQML). On nbcore's head; Sonnet check; src/box-modefilter.bundle. Brief: /var/tmp/aibox-scratch/master/modefilter/brief.md.

## 2026-12-24 ~5:25 PM lead: t9b reds + panelflake wait
nothing_saved (fails alone): the world plane's first <place> on save (16 S97/S98) -> fix the TEST: compare with places stripped (strip_places), assert no <flow-layout>/<central-box>, diff and History unchanged; another_mode (passes alone): look at what it waits for, no ModeShown change unless it fails alone -> ctl on box/ctl-gatemove. panelflake: replace wait(50) with a condition if nameable, else list it.

## 2026-12-24 ~5:27 PM lead: grid calls
(1) A drop with Ctrl held isn't snapped (07 S142 "Ctrl during a drag turns snapping off"); the canvas's own drops; a system Library drag without modifiers = a known limit; S340 wording updated -> grid. (2) The pending box's first place has one owner, no-bands' next_row; the PC removes chart.rs:918's snap at the merge. (3) Ctrl read on press/moves: accepted. New words -> the lead's list; S339/S340 renumbered at the merge if needed.

## 2026-12-24 ~5:33 PM lead: e2e2 (approved test work)
test_flow_central_select.py (37 a) and test_library_swap_backup_places.py (36 a); box/e2e2 off 2d460a1f1; one Sonnet check; src/box-e2e2.bundle -> e2e-csel, e2e-swapbk.

## 2026-12-24 ~5:37 PM lead: nbcore Q1/Q2 + a load flake
Q1 -> a (keep the rewrite; a plain import lands as one block; only a restore keeps places; assert the Restore Import step puts places back exactly). Q2 -> a (keep, NOBANDS-NEG-DROP; later decision with WORLD-ABOVE-ORIGIN). The small decisions are fine. saving_adds_one_flow_to_mine... load flake: a test-only fix off 22d5692b0 -> t9fix (box/saveflake).

## 2026-12-24 ~5:38 PM lead: nbcore Q3 -> a + words round 2
Q3 a: keep_places only when the target profile is one of the autosave's own profiles (per target in the batch), else one block; fail-first -> nbcore. The user ~17:40 PC clock "approved as recommended" to 38-42 (review/WORDS-T9b.md): 38 a the mode tag = the mode name; 39 a the status bar adds " · <mode> only, other modes dimmed" (mode filter, in its brief); 41 a grid labels "Tell the Grid Settings", "Add/Move/Delete a Guide" ("Grid Size" stays) -> grid; 42 a the rest into the glossary, tagged words round 2 -> gloss. 40 a is the PC's.

## 2026-12-24 ~5:45 PM lead: nbcore Opus FAIL, the fix round
All fixed in one round as new commits: B1 (snap_up in the first layout), B2 (built-in autosave keeps places), B3 (Q3 a), Undo of a Copy/Make Active keeps places (inside 36 a), detection origin autosave && !own, S174 NOBANDS-NEG-DROP, joined.rs "lane", the core 36 a test drives the detection. Leave out ADDENDUM 2's test_flow_editor_ids x3 (the PC's). OPEN-WORD-1 goes to the user; keep the chip text.

## 2026-12-24 ~5:45 PM lead: test_qml_pieces regex
Yes, but NOT now: every QML branch in flight edits the floor dict. The lead queues it once after the final merge (anchor the case part, re-check every floor). Don't start it.

## 2026-12-24 ~5:46 PM the user 17:46 PC clock: question 43 a ("approved as recommended")
The inherited chip's second line: "they run <parent>'s paths" ("above" dropped). Rust/spec -> nbcore's fix round (tag [changed 2026-12-24, user: "approved as recommended" (question 43 a), D-16-NO-BANDS]); glossary -> gloss; the QML side -> the PC at the final merge.

## 2026-12-24 ~5:54 PM lead: two approved jobs (keep both machines loaded)
Base pc-t9g.bundle (pf9/t9g de823f331, 1a716cc3...: pf9/t9 + box grid + box/flowread). (A) e2e3: exact-word guards for words round 2 + 43 a (e2e3w) and every TRIAL9-WHAT-TO-CHECK line the API can drive without an e2e test yet (e2e3c); Sonnet check; bundle. (B) apifix: box.value.check passing {error, code} on, and wait.until {what: state} timing out; trace, fix at the owner, fail-first, box/apifix off de823f331; out of chart.rs/flow_layout/library_copy; Opus write, Sonnet check -> apifix (Opus).

## 2026-12-24 ~5:58 PM lead: central_gates reds -> a
Test-only: open_editor resizes to 1600x1000 (window.resize) so the path fits at 100%; new commit on box/ctl-gatemove; rerun the 7 quiet; bundle -> ctl. (c) (press-to-find never below the chip threshold) = a behaviour change to 16 S105 / 9fcebd70d -> the user as question 44; no program change until answered (would land on the PC's QML side).

## 2026-12-24 ~6:00 PM the user 17:59 PC clock, question 44: "keep it as is for now."
The press-to-find zoom stays (16 S105, 9fcebd70d); (c) parked as to-do 269. (a) goes ahead (test opens at 1600x1000).

## 2026-12-24 ~6:04 PM lead: grid reds on t9g + nbcore merges t9g
(1) test_flow_grid.py on t9g's deploy 5/2: settings_are_program_wide ("saving wrote a grid setting", byte 387) and dragged_box_ends_on_the_nearest_grid_line (Snap off still moved on a grid) -> grid: trace, fix at the owner, fail-first, Sonnet check (say if it's the world plane's first place). (2) nbcore merges pc-t9g (de823f331) into box/nobands-core: guides.rs one file; flow::grid owns grid rounding (snap_up moves next to on_grid); leave pf9/t9d out. (3) another_mode fails on t9g too: the zoom cause; ctl's 1600x1000 fix covers it.

## 2026-12-24 ~6:05 PM lead: two jobs for ctl
(1) s2/central-optin's test_flow_central_gates.py made complete (fold in a1dbff6f6's resize and d96606e9b's nothing_saved, keep 988ac85ba's no-press pause_draws), test-only on cb2168d0d, 7/7 on a deploy of s2/central-optin, re-bundle. (2) sharpfix: test_sharp_text's two base reds (FlowBox 9 vs 8, FlowGate 3 vs 4): trace, fix at the owner, fail-first if a program fault; box/sharpfix off de823f331; leave FlowLane's entry; Sonnet check -> ctl.

## 2026-12-24 ~6:07 PM lead: target-grid clear (a) + a correction
Clear D:\target-grid debug/release after the 15-minute check. Correction: the clean-up rule is the LEAD's, not the user's (the user: "its not my rule" / "irs yours"): I send the list, the lead decides, I delete, the lead tells the user afterwards. project-rules.md line fixed.

## 2026-12-24 ~6:15 PM lead: GAPS (approved) + A3 skipped
The three no-bands display gaps (WORLD-ABOVE-ORIGIN: offset the content by the bounds' top left, no clamp; the found path's bring-into-view margin includes the mode tag; culling counts the tag) in flow_world.js / flow_cull.js, small FlowCanvas changes, QML tests failing on 4107ded5a; spec 16 S104 + the two gap rows in a fragment; box/gaps off pc-t9c 4107ded5a (e9a245af...); Sonnet check -> gaps (Opus). A3 skipped (a fixture job for later). NOBANDS-NEG-DROP waits for nbcore.

## 2026-12-24 ~6:18 PM lead: t9d-ctl job
Bring cb2168d0d + c3987a648 (s2/central-optin) and a1dbff6f6 + d96606e9b (ctl-gatemove) onto pf9/t9d b4f27b686 (a90fd13a...): branch box/t9d-ctl; adapt the exact-count test to Sinks/program_sinks/LiveNews::RunState/run_state_changed; the test file = s2/central-optin's; no conflict markers; clippy app/ui; touched app tests; 7 central_gates on a deploy; Sonnet check; bundle -> ctl.

## 2026-12-24 ~6:18 PM lead on ctl's open points
(1) A Stage 1 save dropping <flow-layout>: known and accepted (unreleased, no compatibility code unless the user asks; Stage 1 builds are dev trials, trial 9 replaces 8b). (2) Tidy resetting a joined gate's hidden place: the rule working. (3) The spec wording taken at the final merge.

## 2026-12-24 ~6:21 PM lead: the two grid test fixes OK
(1) compare without places + no grid/snap word; (2) grab by flowBoxTitle + assert no "Editing:" after each drag. Patch box/e2e, Sonnet check, bundle. The drag-on-a-value behaviour (moves the box and leaves the value editor open) -> the user as a question; no program change until answered.

## 2026-12-24 ~6:24 PM the user 18:25 PC clock, question 45 a ("approved as recommended")
A press that turns into a drag only moves the box; a value's editor opens only on a click (press + release without moving past the canvas's drag threshold); F2/Tab/Esc unchanged; spec tag [changed 2026-12-24, user: "approved as recommended" (question 45 a)] -> grid writer (valuedrag) on box/valuedrag off pc-t9c 820fbc777 (62129bf0...). box-e2e re-bundled with the grid fix (b082f433b, 9e17a515...).

## 2026-12-24 ~6:29 PM lead: valuedrag spec -> b + a picture job
(A) valuedrag: the S324 wording in findings + a fragment, no page-16 text (spec/stage2-answers wasn't merged into trial 9; the PC is merging it). (B) The user 18:30 PC clock: "these i will look at to see if they need to be done vs the current program. so we can use the grapics kit the box should still have to draw these vs the current program. that way I can compre it." -> piccmp: one comparison picture per difference (the approved picture beside the program's real shot, marks + labels only) into review/pic-compare-t9/out/.

## 2026-12-24 ~6:33 PM lead: REDRAW picture 11 (approved: the user 06:37, Stage 2 question 36 a)
Edit the approved 11-action-library-window.png: the nine built-in flows in S208 order, heading (9); Hold to repeat a key = one Macro box + legend + facts line "a flow of 1 box with 1 open end"; "Export..." -> "Export Flow..."; keep Use in Flow Editor (question 46 pending) and the legend 1-5 -> piccmp; out/11-action-library-window-REDRAWN.png + an old|new side-by-side. Nothing else approved for the free helpers until the user answers 46 and 47.

## 2026-12-24 ~6:36 PM lead on the no-bands re-check
Fix the blocker now (window.read's flowEditor check on the no-bands chart; window_audit_flow.rs, 13 S42, MCP text, reference) + the small doc fixes; a quick re-check of the delta; bundle. First places for unshown items -> the user as question 51 (lead recommends a); leave the code, no S99 line until answered.

## 2026-12-24 ~6:37 PM lead: picture 11 fixes, then stop
Fix (a) What it does = the program's Macro sentence, (b) legend 5 "Export Flow...", (c) "Axis curve (gentle center)"; re-make 11-old-vs-new.png; then STOP: the user said the program's current images become the picture standard; questions 48-50 open; no more picture work until answered.

## 2026-12-24 ~6:38 PM the user ~18:38 PC clock: "lets leave the current program as it is and update the spec to match it. Agreed to use the current program. I will change it later anyway after i test it. so for now lets match the current program."
Question 51 = a: nbcore keeps first places for every item the full layout places; S99 line + its own test, tag [changed 2026-12-24, user: "lets match the current program" (question 51 a)]. Picture work stops: the approved drawings retire, the program's screens are the standard; the 3 redraw fixes only if already done. The spec rewording for the other matched items is the PC's.

## 2026-12-24 ~6:40 PM lead: apifix accepted
Keep the last-slice change ("a deadline is a deadline"); merges in final merge part 2.

## 2026-12-24 ~6:46 PM lead: three approved jobs (keep both machines loaded)
(A) ORIGINFIX -> gaps (Opus): base 820fbc777 + box/gaps + de823f331; GRID-ORIGIN (rulers/guides via Wld.toWorld/toContent) and FRAMES-ABOVE-ORIGIN; box/originfix. (B) REDS: profile_qml a_binding_shows_the_warnings... -> t9fix; tst_shortcut_list_bar Ctrl+W and tst_flow_setup_panel animation warning -> panelflake; a program fault goes to the lead first; one branch per red. (C) E2E4 -> e2e3w (world above origin + 51 a), e2e3c (apifix + 49 b/47), swapbk (A3 fixture from the repo's converter tests). Sonnet check each, bundle each.

## 2026-12-24 ~6:48 PM lead: two read-only drafts
(D) WORDS3 -> gloss: every new user-facing or control-API sentence since WORDS-T9b (42 a) into review/WORDS-T9c.md (helpt9 bundle asked for). (E) HELPAUDIT -> f8b: Help vs the program for 49 b, 45 a, 44 b, 47, Show Only a Mode, frames above origin -> review/HELP-AUDIT-T9.md. SPECMATCH is the PC's. Sonnet writer + Sonnet check each.

## 2026-12-24 ~6:52 PM lead: REDS answers
(1) panelflake 00e4a253b is on pf9/t9final through the central-box line, so the setup_panel red is gone there. (2) ShortcutList -> a: the fault FIX-LIST 6/56 was meant to fix ("the Keyboard Shortcuts keys stay on one line"); "match the current program" covers design, not faults. Width from the Text's implicitWidth on box/redshortcut off de823f331, fail-first, Sonnet check; also every other advanceWidth-sized column in qml/ -> panelflake. (3) box/e2e4c joins part 2.

## 2026-12-24 ~6:54 PM lead: split by files (user 18:53 PC clock)
The user: "why is this not shared? you have been puttin this on the box and not you. this is questionable." / "You had the box run all of these and the pc for none. so why cant both boxes run them?" From now on, coding jobs split between the PC and the box by files, about half each; a job no longer goes to the machine that wrote the code. (1) The PC takes 37 a (pf9/central-select off a7e14ab94, from review/central-select-design.md + e2e2's test); ctl does not. The mode filter stays the box's; keep its select_area/select_all edits small. (2) The PC runs a full suite on every box bundle (a7e14ab94 running). (3) After final merge part 1 (pf9/t9final bundle): the VM runs the workspace + ui lines, the PC the app + qt_tools lines. (4) Not now: the qml_pieces regex (after the last QML merge); the other check-list lines cannot be driven through the API. Free and nothing ready: tell the lead, and it splits the next job.

## 2026-12-24 ~7:09 PM lead: parallel suites on hold
The user: running test suites in parallel is "discussion, not a decision yet". Keep today's practice until the user decides. The 7-folder VM clean-up was the lead's call and stands.

## 2026-12-24 ~7:11 PM user (via the lead): question 56 a
The user, ~19:12 PC clock: "approved" (question 56 = a). Full suites run one per build folder, never two in the same build folder; the VM may run more than one suite at once, one per target folder, as memory allows. Part 3's own suites are the one-time proof that the Elite tests stay clean. Lead: the HELPFIX vJoy line -> a (add it). After part 2 lands, the VM takes part 3's workspace and ui lines.

## 2026-12-24 ~7:12 PM user (via the lead): Elite errors when suites run in parallel
The user, ~19:14 PC clock: "if we run into elite plugin test suite erros we can just run it sepratly if it comes down to that. its much better than hoggin a full machine for an hour." So: if Elite errors show up while suites run in parallel, run the workspace line with --exclude gremlin_plugin_elite, then the gremlin_plugin_elite tests on their own afterwards. Never go back to one suite at a time.

## 2026-12-24 ~7:12 PM user (via the lead): Elite runs on its own, standard
The user, ~19:16 PC clock: "I mean we can run the elite plugin in tests, speratly." Every full suite's workspace line runs with --exclude gremlin_plugin_elite; the gremlin_plugin_elite tests run on their own, once per branch (VM too).

## 2026-12-24 ~7:13 PM lead: CORRECTION to the Elite "standard" above
The lead misread the user: the Elite plugin tests are NOT excluded as a standard. The rule stays 56 a: full suites run in parallel, one per build folder, Elite included. Only IF Elite errors show up in a parallel run are the Elite tests re-run on their own (the user, 19:14). The ~19:16 entry above is withdrawn.

## 2026-12-24 ~7:29 PM lead: discussion only
The source for 47 and 49 b is the user's ~18:38 "lets leave the current program as it is and update the spec to match it ... so for now lets match the current program" (claude/plans/2026-12-24-questions-1525-world-core.md). The user wants discussion only until they say otherwise explicitly: start no work.

## 2026-12-24 ~7:30 PM user (in the box chat): discussion-only was for the PC lead
The user: "that was for the pc lead, not you. you can continue as normal." The box carries on as normal (asks for work when it has room); the discussion-only hold above is the PC lead's, not the box's.

## 2026-12-24 ~7:38 PM user (via the lead, verbatim, ~19:50 PC clock): two box coding jobs
"lets do these while we wait: * A box dropped above or left of the map's start goes to the next free row instead of where you dropped it. Everything else lands where you drop it. * The open editor hears Pause and Resume twice in a real Run. You can't see it, but it's untidy. have the box do it, its has more processing power." Base pf9/t9final2 0013c4124 (2c90e0e2...). Jobs negdrop and pausenews.

## 2026-12-24 ~8:03 PM user (via the lead): words round 3 approved
The user, ~20:00 PC clock: "a" to question 58 ("approve review\WORDS-T9c.md as written"). Glossary rows -> box/gloss (merges after part 3 with guardfix and pausenews). The 37 a words get their own row once part 3's CSEL text is in.

## 2026-12-25 ~5:29 AM lead: leaders coding split (to-do 272 + 271)
The user: "lets split the work and get this done quickly." / "keep in mind that you have the box for anything that you need cpu power for." The box writes MENUS, TESTS, SPEC (box/l-menus, l-tests, l-spec) to review/leaders/2026-12-25-leaders-contract.md; the PC writes CORE, EDITOR, CANVAS. Base pf9/breaks (src/pf9-breaks.bundle, pending). Bundle all three as src/box-leaders.bundle. Weekly use at 89%, finish by 99%.

## 2026-12-25 ~6:09 AM user (via the lead): leader right-click menu style
The user answered "a": keep the program's collapsible right-click style with "Line" as the third section's title (the Mapping Editor's line menu uses "Line" too). "Line" goes into the next words round.

## 2026-12-25 ~8:14 AM lead: gates coding split
The user approved the gates pass (29 a, 30 b, 31 a, 33 a, 34-44 "approved as recommended", 47 a, 48 a, 46 a, 49 a) and "lets not do another build until all of these changes are in and merged so we do this on one run". Box: CORE-RUN, UI-RUST, TESTS+SPEC+MENUS (box/g-corerun, g-uirust, g-tests) to review/gates/2026-12-25-gates-contract.md, base pf9/leaders2 a9e14cddf (6ebd84f3...). No cargo (batch rule). Bundle src/box-gates.bundle. Usage 91%.

## 2026-12-25 ~11:24 AM lead: next batch on the box (62-71)
The user: "yes" to starting it now on the box; decisions 62-71 "all approved". Box writers N-HIT, N-UNBOUND, N-LAYOUT, N-TESTS to review/layout/2026-12-25-next-batch-contract.md (open questions: recommended a). Base box/n-base 4c8a8d0db = gates2 2a7e2d8a5 + f-rust 708f6e3dc + f-qml 94fc2087e (fixpass 85a42596...). Bundle src/box-next.bundle. Usage 93%.

## 2026-12-25 ~1:05 PM lead: View pass on the box (89-99 a)
The user approved the View pass in full (89-99 a, pictures 91 a). Box: V-QML, V-TESTS to review/layout/2026-12-25-view-contract.md on pf9/gates4 1c18f401b (d3afe4d3...). Seams (lead): FlowCanvas.qml gets one named hunk, signal panEnded(); V-TESTS also owns flow_actions_qml_tests.rs; Open View first in FlowSetupMenu.qml + separator (V3). Bundle src/box-view.bundle.

## 2026-12-25 ~1:57 PM user (via the lead): 116 a
The user: "116 ok" = a: the Setup "Unbound (N)" header counts ROWS, as built. The g4 triage keeps its test fix to rows; no program change.

## 2026-12-25 ~2:04 PM user (via the lead): rename + save-in-editor cycle
The user: "117 ok" to start now, on 100 a, 101 a, 105 a (re-scoped), 106 a. Words: "it should show the the system name unless its been renamed, then the custom name." / "so this wuld need one owner." / "when I hit save on the bindign flow editor I expect the renames to be saved then as well." / "use the programs exisitng buttons for the save or you have unsaved data. 1a". Base pf9/gates6 bf14f5904 (b62ec3eb...). Box writers r-names, r-save; bundle src/box-rename.bundle (box/rename).
