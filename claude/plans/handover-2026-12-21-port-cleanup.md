# Handover 2026-12-21 06:40 — port clean-up (read this first after compaction)

## Where everything is
- Integration branch: **act/stage2**, worktree **E:\RustBuild\wt\act-stage2**, HEAD **d110e4649** ("Merge branch 'gf-osc'")
  plus ONE uncommitted edit: claude/program-map/03-modules.md line ~627 tag fixed to
  `[test: `rs:core::module_pictures::tests::remove_image_retries_a_picture_that_is_held_open_for_a_moment`]` — COMMIT IT.
- 2.0.7 is installed on the user's PC (06:17 Dec 21, from a5899750c + the 2 release-notes lines). NOT released (user q20 a):
  release-notes/2.0.7.md line 2 says "Not released yet" — must go back to "Released <date>" before publishing (tools/release_body.py strips only that exact form).
- Nothing pushed. No build/install since 06:17. User: build + full run + CI mirror + picture compare ONLY at the very end, after all code changes.
- Compile checks after EVERY merge (user approved, q16 a): all three CI clippy lines + fmt (memory compile-check-after-merge.md):
  `source /e/RustBuild/j3env.sh; export CARGO_TARGET_DIR=E:/RustBuild/split-rust1; cd native; cargo fmt --all; cargo clippy --workspace --all-targets --features gremlin_ui/qt_base --release -- -D warnings; cargo clippy -p gremlin_app -p gremlin_input_tester --features gremlin_app/qt,gremlin_input_tester/qt --all-targets --release -- -D warnings`
  then run the NEW tests of the merged branches (targeted cargo test filters). Map guards: test/unit/test_spec_test_tags.py, test_program_map_covers_files.py, test_docs_index_covers_files.py (poetry python).
- 06:40: GF-UITEXT/GAP-DEVCLASS/GF-OSC are merged, compile clean in all 3 configs, their new tests PASS (core 34, app osc 52, os_win osc_net 27, ui 19). HEAD after records commit: 23f57708a.

## Branches DONE, waiting to merge into act/stage2 (merge, settle conflicts, compile check, run their new tests)
- gf-editor (c86763b4a) — editor bugs 32.1/.4/.7/.13/.14, 33f/g; edits Rust test side_panel_state_qml_tests.rs (compile!).
- gf-elite (2cb04006f) — Conflicts layout 32.8, 33b allow-writing typed folder (Rust host/plugin/manifest: compile!), catalog additions.
- gf-diag (337c1292f) — 33j folder scrub in diagnostics zip.
- gf-ssm (2a0c89072) — 32.6 UAC hold (adds windows feature Win32_System_RemoteDesktop), 33h controller match by instance.
- gf-gapdocs (0efc558b3) — ~62 gaps closed, ~60 retired, hands-on checklist = to-do 225 (renumber if clash). Its 03:627 note = already fixed by the lead.

## Agents STILL RUNNING (wait for their reports)
- GF-LIBRARY (branch gf-library): 32.5 picture digest, gripe 38, 32.12 export name alias, 33d one pack version 2, dup helpers.
- GF-RUNTIME (gf-runtime): 32.2 plugin mode, 32.9 flicker, 32.10 Xbox trace, twin name, stale watch, pack temp folders, 32.15 undo-delete-mode test, 33k spec, set_switched cfg(test).
- GF-UNDO (gf-undo, act/stage2 merged in at de0bbed31): building ONE Undo Import owner (core/src/import_undo/), Module kind follows Restore Import rules (user q35-38 a), one slot per window (q39 a). Design: claude/plans/undo-import-one-owner.md.
- AUDIT-TAGS-A (read-only, pages 01-07): matches "[test: none (… Rust tests cover it)]" tags to Rust tests. AUDIT-TAGS-B (pages 08-13) DONE: 116 covered (retag list in my message history; save it), 53 partly, 11 none — NONE/PARTLY must go to the user for disposition (user: "bring the gaps to me").

## Approved, NOT yet started (start after the merges above)
- FOLLOWUP (may compile): q34 a profile keeps "Left stick (2)" (update saved answer core device_pack/testdata/new2_profile.xml + S59b); q40 a OSC allow-list zone `fe80::1%eth0` matches address; q41 a Elite area names accepted (note); q42 a Plugins window "Files it can change" lists an allowed typed folder (app/src/plugin_host/mod.rs ~643); q43 a Width/Height `linkSize` added to core device_pack MAP_VIEW_KEYS; q44/45 a Save Diagnostics sentence (APPROVED text): "This saves one zip to send with a problem report. Tick what goes in it. Your user name is replaced by <user>, and your user, data and Library folders by <user folder>, <data folder> and <library folder>." + update test/parity_ui/test_diagnostics.py:102; MCP text tools/gremlin_mcp/server.py:1795; 33h second half: SSM Devices list shows two rows for two same-model sticks (row key + ~300 goldens in ui screen_saver_window/testdata/golden.json and test/golden_files/ssm_backend_expected.json — needs compiler).
- GF-DEVMAP: page size owner exposed to QML (ui device_map/hardware.rs page_size → VkbRigEditor worldPageW/H), G12 two label producers (device_map/chips.rs vs labels.rs), G8 three photo writers, J1-G(f) three write_problem copies (os_win diagnostics.rs, ui device_map/hardware.rs, core library_build.rs), Leader menu rows in qml/help/device_mapping_editor.js.
- GF-EDITORAREA (wave B for the editor files): remove profile_xml::py_float alias (editor importers), OSC id copies (action_editors/macro/types.rs, osc_guid_is_cores test, macro/editor.rs:542 → device_class), 13 stale #[allow(dead_code)] in action_editor_models/simple_support.rs, action_editors/macro include! → mod, editor-area comments (DOCSUI list: action_editor_host.rs:7,:54, action_editor_models.rs:6,:3915, macro_editor.rs:10,:695, macro.rs:859, rest_world.rs:5, "made by" lines in editor tests), RUSTDEAD's dead editor items (detached_id, rc_widget_size, is_detached, set_deadzone_raw, variant_address…), plus wave-B REVIEW of the editor typed-calls rework and the new input path.
- GF-TRUTHY: remaining truthy copies core config.rs:1443, device_aliases.rs:142, history_modules.rs:208, osc.rs:427, screen_saver/disabler.rs:997, ui backends/update.rs:107, action_editors/base.rs:290, macro_tag.rs:289; ui window_plumbing/windows.rs:384 py_float duplicate; Undo-path retry in ui backends/modules.rs remove_pictures_soon vs new core remove_picture_file_soon (one owner).
- q19 a (queued LAST): replace the editors' Python-style error type (PyError) with a plain one; update log lines and saved answers (no screen changes). Also Sensitivity window's string layer shares it.
- 06 S100 etc. tag-audit NONE/PARTLY disposition → ask the user.

## Then the END
one build (bash /e/RustBuild/stage2-build.sh) → open every window → full run (test/run_tests.py --parts 6 test/parity_ui test/behaviour + unit) → CI mirror (bash /e/RustBuild/ci-mirror-stage.sh /e/RustBuild/wt/act-stage2) → pyright baseline refresh (`tools/pyright_baseline.py --update`) → picture compare (rule) → installer (stage2-inst.sh) → ask the user to install → living documents full check (map counts, Help, README, AGENTS.md, indexes, todo, handover) → push only with the user.

## Records written today
- Sweeps: claude/audits/2026-12-21-port-cleanup/ (SWEEP-*.md, INPUT-THREAD-TRACE.md). Reviews + audits: E:\RustBuild\audit-port-cleanup\review\ (REVIEW-*.md, AUDIT-GAPS-A/B/C.md, FIX-RULES.md, GAPFIX-RULES.md) — copy them into claude/audits/2026-12-21-port-cleanup/ before the end.
- Plans: claude/plans/action-editor-typed-calls.md, undo-import-one-owner.md (gf-undo).
- Memory: compile-check-after-merge.md (all 3 clippy lines), separate-question-sets.md (keep original question numbers).
- TODO for the lead: timings.md rows for today's work (not logged yet), todo.md items for queued work if the session ends, handover file claude/plans/handover-2026-12-19-program-plugins.md new section.

## User's standing decisions today (all "approved as recommended" unless noted)
1-33 port clean-up set (see chat); 17 a/18 a joystick claim check + unplug releases (done, JOYGATE); 19 a plain error type (last); 20 a not released; 21 a OSC test waits real time (done); 22 a retire 3 spec lines (done); 23 a "not bound" (done); 24 a pack comparisons (done; new2 differs → q34 a); 25-29 a gaps (done/in progress); 30-33 a gap dispositions; 34-45 a (above).


## Tag audits (q28)
- AUDIT-TAGS-A (pages 01-07): 529 statements: 138 covered, 239 partly, 149 none, 3 retired-but-tagged (01 S182, 03 S94, 04 S65). Most NONE on 05 (S163-S181) and 07 (S39-S161) are QML/gesture behaviour — the tag 'Rust tests cover it' is false for them; needs 'none (UI only)' or new Qt Quick tests. 02 S30 contradicts 03 S46 (Module Setup Save while unplugged) — ask the user. Full table: claude/audits/2026-12-21-port-cleanup/review/AUDIT-TAGS-A.md.
- AUDIT-TAGS-B (pages 08-13): 180: 116 covered, 53 partly, 11 none. Table + retag list: review/AUDIT-TAGS-B.md.
- NEXT: one agent retags all COVERED rows (run test_spec_test_tags.py after); bring NONE/PARTLY lists to the user for disposition (write tests / mark UI-only).

## Standing rules added 2026-12-21 morning (read after a compaction)
- Keep files split (user: "are we still keeping the files split and not making huge files? ... make sure you save this"): no program file over 1,500 lines; new owners in small modules; tests in <name>/tests.rs; every agent brief carries the size limit; line counts checked after every batch of merges. Memory: keep-files-split.md.
- Any status request gets the FULL checklist form (status line, where we are, every group with % bar and [x]/[ ] lines, waiting for you). Memory: status-as-checklist.md.

## 07:42 state (read first after a compaction)
- act/stage2 HEAD has all gap fixes + 7 of 8 splits merged; core compiles. FIX-UIQT (ui crate, act-stage2 tree, target split-rust1) and FIX-APPOS (app/os_win/drivers, target split-rust2) are making the splits compile IN the act-stage2 tree — don't commit there with `git add -A`; commit only named paths (`git commit -- <path>`): commit 26b4d81a8 picked up FIX-UIQT's staged `git mv` of the macro bridge.
- Waiting to merge: branch merge-docs (MERGE-DOCS pre-merging doc-records, doc-map, doc-help, doc-notes, tag-partly, ui-small, retry-owner (+ lead fix fec4369b1: sharing violation = held), entity-data, spine-test, split-qml); plus sweep-paths (cff12c4fe keeps the bridge in src/), q19-pyerror, gf-copyundo, fix-libtests, fix-installer when done.
- Running: FIX-UIQT, FIX-APPOS, Q19-PYERROR (q19 a), GF-COPYUNDO (6 a + 8a-11a), FIX-LIBTESTS, MERGE-DOCS, REVIEW-CORE, REVIEW-UI (read-only), FIX-INSTALLER.
- User answers today (all "approve as recommended"): 1 a FU-SSM twin rows; 2 a honest tags; 3 a 02 S30; 4 a shared write_problem wording; 5 a G12 one label owner; "split the big files too" (by subject); 6 a Copy Undo into the one owner; 7 a one picture removal retry (held open only); 8 a-11 a Copy Undo details.
- New standing rules: keep-files-split (CLAUDE.md section + test/unit/test_file_sizes.py, uncommitted in act-stage2 until the last split lands); status = full checklist form; keep 10 agents busy (3-min SLOT-CHECK Monitor).
- CI mirror script now runs every ci.yml step incl. cargo deny, the Python check job, package manifest (E:\RustBuild\ci-mirror-stage.sh, .bak kept).
- End: merge all → fmt + 3 clippy + tests + size guard → build (stage2-build.sh, after the last QML change) → open every window → full run → CI mirror → picture compare → installer (manifest check now in stage2-inst.sh) → ask the user to install → living documents check → push only with the user.

## Standing rule added 08:18
- Keep ten agents busy (CLAUDE.md section + memory keep-ten-agents-busy.md): a 3-minute SLOT-CHECK Monitor, re-armed at every 30-minute expiry in the same turn; each check starts agents or lists the blocked work with reasons. User asked twice for more agents and once why the timer wasn't reset.

## 08:25 state (read first after a compaction)
act/stage2 HEAD 284286ce4+ (everything below "merged" is in it). Full check (fmt + 3 clippy + all crate tests, app twice) running on it (task check7; os_win 1 failure now fixed on branch fix-oswin-diag 13b42b860-amended, core/app/drivers/elite/actions/helper pass; ui result pending).
### Merged into act/stage2
gap fixes (gf-*, fu-*), tag-retag, tag-honest, 8 splits (by subject), FIX-UIQT/FIX-APPOS compile fixes, merge-docs (doc-records/map/help/notes, tag-partly, ui-small, retry-owner(+fec4369b1 sharing violation), entity-data, spine-test, split-qml, sweep-paths, fix-installer, fix-libtests), gf-copyundo (+review fixes d78d1b498), fix-elitetick, merge-2 (fix-confirm, fix-ui-nits, fix-applog, pyerr-b, pyerr-c, fix-runq), fix-runq2 (+15 a), q19-pyerror, size guard test_file_sizes.py (passes), rules commits.
### Waiting to merge
- merge-pyerr (MERGE-PYERR agent, target E:/RustBuild/split-rust2): merging pyerr-a, pyerr-d, pyerr-e, screen-words, pyerr-f onto act/stage2 + compile fixes + crate tests. Known overlaps: app main_run.rs PyError (fix-runq) vs MainError; chips ChipsError vs DestError.
- fix-oswin-diag, doc-notes2 (617cad849; merge its "Allow writing" line with the earlier one), doc-glossary (42706d9e9), doc-help2 (f62d87005), doc-tmptracker (8b5947609).
- Being written: oserr-helper (core os_errors/plain.rs, 22 a), oserr-callers-a (5 verified places, 22 a), comments-os, comments-actions (19 a).
### Queued after merge-pyerr (all approved "as recommended", 2026-12-21)
- 18 a: 12 on-screen texts (OSC load note x3, Logical Device note, History "couldn't be restored", Device Pack get_of + py_int_strict, Scripts x4 (thread, negative key, type mismatch, property mismatch + missing quote), Tools window Auto Mapping RUN path mapper_wiring.rs:69 "No profile is open, so Auto Mapping can't run." — screen-words wrongly gave :69 the undo text).
- 20 a: glossary fixes — "The Run ended with an internal error (see the log)."; box words not XML/profile data/internal → unreadable file/profile/program error; Device Pack "the file's contents are not in the expected form"; Scripts "This variable can't hold a button, axis or hat."; Input Tester "The Input Tester isn't available." everywhere (input_tester_link.rs:42, hidhide_window.rs:35); Save Diagnostics "<user name>" and "Device Library folders"/"<Device Library folder>". Small detail done by lead: menu "Undo the import" → "Undo the Import" (D15) — STILL TO DO.
- 19 a: comments in core/ui/app (≈3,900 lines) reworded, 4 agents by crate; helper renames (py_* etc., ≈2,700 uses) AFTER the release.
- 22 a: remaining 6 places (editor_install, history_search, library_rows, library_store gmap, move_to, profile_host failed_file + module_pictures save) after SCOUT-OSERR2 trace.
- Spec rows: move "[decided 2026-12-21]" lines (screen-words pages 02/04/08, pyerr-c page 05) into section-12 tables; page 01 row for 16 a.
### Today's answers (all "approve as recommended" unless noted)
1 a SSM twin rows; 2 a honest tags; 3 a 02 S30; 4 a shared write_problem wording; 5 a G12 one label owner; split big files by subject; 6 a Copy Undo one owner; 7 a picture removal retry (held open only); 8-11 a Copy Undo details; 12 a no stale start-failed box; 13 a plain error words; 14 a Make Active asks; 15 a refused Stop answers at once; 16 a start box own words; 17 a six screen texts; 18 a/19 a/20 a/22 a (via 21 a).
### Prepared for the end
- Picture compare: E:\Claude\claude\s\697978981186\scratchpad\pictures\ (README, run_picture_compare.sh, test_piccmp_shots.py, pairs.json — PREP-PICTURES finishing the "needs a state" pairs; 5 known differences in README).
- Open every window: E:\Claude\claude\s\697978981186\scratchpad\windows\open_every_window.py (off-screen test mode, temp home on E:, 480 s limit).
- CI mirror now runs every ci.yml step incl. cargo deny, Python check job, package manifest (E:\RustBuild\ci-mirror-stage.sh, .bak kept); stage2-inst.sh runs the manifest check.
### End sequence
merge all → fmt + 3 clippy + crate tests → build (stage2-build.sh) → open every window (script) → full run → CI mirror → picture compare (script) → map/README recount + living docs → installer → ask the user to install → push only with the user.
### Rules added today
keep-files-split (CLAUDE.md + test_file_sizes.py), keep-ten-agents-busy (CLAUDE.md, 3-min SLOT-CHECK re-armed every 30 min), full status form, commit only named paths while agents work in act-stage2 (`git commit -- <paths>`).

## 08:32 update
- Merged since 08:25: comments-actions, comments-os, comments-elite (19 a comments for actions, os_win, drivers, input_tester, helper, ctl, ui_shim, scripting; comment lines only, checked). Records 11be33809.
- Full check (check7) finished: fmt + 3 clippy clean; tests pass in core, drivers, elite, actions, helper, ui (1,318); os_win 1 fail (fixed on fix-oswin-diag); app 3 fails → FIX-APPTESTS (branch fix-apptests).
- Picture scripts: all 5 modules collect (27+4+10+5+9 tests) with `-p conftest` and PYTHONPATH "test;tools/gremlin_mcp;repo" (Windows `;`).
- Done, waiting to merge AFTER merge-pyerr (they are based on it): fix-review3 93d742fe6 (REVIEW-3 findings 2-5), oserr-callers-b (running).
  Based on act/stage2: oserr-callers-a 51f8ec984 → oserr-fixup (running: REVIEW-OSERR findings, plain_reason_named, power_requests/http/mbcs texts), oserr-helper (running; told: code 15/1314 words, code-5 wording without inner parentheses, plain_reason_named).
- Running: MERGE-PYERR, OSERR-HELPER, FIX-APPTESTS, OSERR-CALLERS-B, OSERR-FIXUP, COMMENTS-POLISH.
- **23 a (user, 08:31): the "could not start" box shows the message alone ("Run isn't available. Restart the program and try again."); kind and code go to the details and the log; correct the page 01 "program's own error words" decision text (it said nothing on screen changed).** Do it in the 18/20 wave.
- Still blocked on merge-pyerr: 18 a + 20 a + 23 a texts, 19 a comments for core/ui/app, spec tidy ([decided 2026-12-21] lines on 02/04/08/05 → section 12; page 01 row for 16 a).
- Records: review/REVIEW-3.md, review/SCOUT-OSERR2.md. REVIEW-OSERR findings went straight to OSERR-HELPER and OSERR-FIXUP.

## 09:05 state (read first after a compaction)
- act/stage2 HEAD 329140587: has the OS-error helper + callers A/D/E/fix-up, fix-oswin-diag, fix-apptests, doc branches (glossary, help2,
  tmptracker, notes2, todo, s98), comments for actions/os_win/drivers/... (first wave), two lead compile fixes (64d5544e7).
- **merge-big** (worktree E:\RustBuild\wt\merge-big, agent MERGE-BIG, target split-rust1): merging onto act/stage2 everything else —
  merge-pyerr (error words; re-merge its tip c2a08fdba+), fix-review3, oserr-callers-b/c, diag-tokens (texts-a, texts-b1), texts-b2,
  spec-tidy, fix-oserr-core (oserr-core), writeprob-one, truthy-rest, comments-merged, oldnames-small, oldnames-app, fix-oserr-act,
  comments-2 (all later comment/old-name/test-comment passes). Then fmt + 3 clippy + all crate tests + guards. At 09:04 it was in clippy 2/3.
- **batch-2** (d4134038e, from merge-big 8d18d983b): texts-props + texts-histset (26 a), doc-relnotes, map-new, doc-testnames(+2cc18426c),
  held-ui (+polish), held-app (+polish). Merge into merge-big after it compiles, then held-core (polish running), fix-rf (running).
- Running at 09:05: MERGE-PYERR (last tests), MERGE-BIG, REVIEW-TEXTS, REVIEW-MERGE (read-only), FIX-RF (REVIEW-FIXES findings: 3 tests,
  recovered_code errno map, "its folder isn't there", busy = any OS error except NotFound 2/3, update.rs truthy check), POLISH-HELD-CORE,
  DOC-TIMINGS.
- Answers since 08:32: 23 a (box shows message alone), 24 a (zip placeholders <user name>/<Device Library folder>), 25 a (Help + S98: no
  error dialog), 26 a (damaged action settings + History setting restore in plain words). All built on branches above.
- Lead small decisions: "a series of values" (OSC list), "The Device Library couldn't make that change." (empty refusal), "The saved value
  of 'x' is empty.", code-5 words without inner brackets, vanished module file = missing, transient OS read errors = busy ("try again"),
  "isn't a valid id" for a bad saved id, save to a missing folder = "its folder isn't there".
- Records: review/REVIEW-3, SCOUT-OSERR2, REVIEW-OSERR2, SCOUT-PYFORM, SCOUT-OLDNAMES. Picture compare expected differences:
  E:\Claude\claude\s\697978981186\scratchpad\pictures\EXPECTED-DIFFS.md (V20, G80, G64 wording; DME/Module Setup/main window layout risk).
- Next: merge-big compiles+tests → merge batch-2, held-core, fix-rf → compile + tests again → fast-forward act/stage2 → whole-day review
  workflow (ultracode on) → end sequence (build from the merged tree, open every window, full run, CI mirror, picture compare, living docs,
  installer, ask the user, push with the user).
- 09:10 answers: 27 a (OSC / Logical Device note reasons reworded: given to FIX-RT on branch fix-rt), 28 a (save to a missing folder keeps
  "its folder isn't there"; FIX-RF 6a992dd8a reworded spec 04 S13 accordingly). fix-rf and fix-rt join merge-big after its compile.

## 10:50 state (read first after a compaction)
- act/stage2 = 12510656f: ALL of today's work is merged (final-merge 88707a9eb = merge-big + precheck-b2 + every fix branch). Compile
  check on final-merge: fmt + 3 clippy clean; crate tests pass in core, os_win, helper, ctl, actions, ui (1325), app except 2
  app/tests/window_audit.rs tests that start the old installed exe (judge after the build). Python guards 26 passed on act/stage2.
- Answers since 09:10: none new. User rules added today: status lines carry start time, run time and expected length for each running
  step (memory status-as-checklist); only LARGE impactful decisions go to the user, small clear fixes I just do and report (memory
  decide-small-details).
- END SEQUENCE started 10:50: build (stage2-build.sh) → window_audit tests against the new exe → open every window
  (E:\Claude\claude\s\697978981186\scratchpad\windows\open_every_window.py) → full run → CI mirror (ci-mirror-stage.sh) → picture
  compare (scratchpad\pictures\run_picture_compare.sh; expected wording differences in EXPECTED-DIFFS.md: V20, G80, G64) → living
  documents → installer (stage2-inst.sh) → ask the user to install → push only with the user's word.

## 12:30 state (read first after a compaction)

End sequence, act/stage2 HEAD 17c4de4dd. Done: build (11:09, newer than every Rust
change), unit tests, pyright, window audit, open every window, behaviour 214, window
suite 442 + Elite fix, living documents, CI mirror (Python job, clippy x3, deny, cargo
tests), picture compare (all 62 pairs checked; recipes fixed by FIX-PICS / FIX-PICS-ELITE
in the scratch pictures folder; no unexplained difference), installer rebuilt 12:27
(dist/Gremlin-Platforms-R2-2.0.7-Setup.exe, manifest 46 passed, holds both fixes below).

User answers 12:24 ("all as recommended, except for 3, b"; then "continue", away for hours):
- Q1 b: Output View not-claimed section matches picture 11 (7ecbb14c2, D-03-NOT-CLAIMED-LOOK).
- Q1 (install) a: silent install once every check passes, start via Explorer, version stays 2.0.7.
- Q2 a: push act/stage2 after the install and a clean CI mirror; no release, no tag.
- Q3 b: Elite empty-area text (17c4de4dd, D-PLUGINS-EMPTY-AREA).

Left: FIX-ORDER (worktree fix-order, 8 order-dependent window tests) -> merge -> redeploy
E:/RustBuild/act-stage2-deploy (the -v11 deploy folder is a side copy for checks) ->
random-order window run (GREMLIN_TEST_PART_LIMIT=2400, fresh temp USERPROFILE) -> Python CI
mirror job -> rebuild installer if code changed -> install -> push. Any failure: no
install, no push, write the status here and in the chat.

## 13:35 state (read first after a compaction)

End sequence done except the CI result. After the 12:30 state: FIX-ORDER (7 tests), Elite
Hardware row anchors fix (32cfdd899), FIX-ORDER2 (axis editor: Device Pack left the stick
claiming buttons only), FIX-ORDER3 (Elite banner timing race), HANG-CHECK (no hang; the
Xbox card left selected; log stamps are run-relative, not clock times). Final random-order
window run seed 13: 445 passed, 0 failed. Unit 1315 passed, behaviour 214 passed, lint 0 new
(ruff baseline 610 -> 591).
Installed 13:31 (user answer 1 a): dist/Gremlin-Platforms-R2-2.0.7-Setup.exe silent, exit 0
in 7 s; started via Explorer 13:31:50 (gremlin_platforms pid 5136); profile loaded, no log
errors. Data backup E:\RustBuild\backup-2026-12-21-end (787 files, 335 MB, identical).
Pushed 13:33 (user answer 2 a): CI only runs on rust-port / Gremlin-Platforms, so act/stage2
HEAD was fast-forwarded onto origin rust-port (aa889ccc1..8708f7789); act/stage2 itself is
not on the remote. CI run 50881698743. No release, no tag, Gremlin-Platforms untouched.
Open for the user: to-do 226 (Output Module Setup with the Xbox card selected opens
nothing); the gremlin MCP tool fails to load in this session ("No module named 'gremlin'").

## 14:55 state

CI run 50881698743 failed: check (to-do 226 lacked "checked", OPEN count 13 -> 14; fixed
locally ca265c845) and rust "Tests (Qt UI crates)" pictures_ffi::tests::pictures_match_python
(runner only; passes 3/3 here; same step failed 12-20 with the_qt_cases_match_python; CI on
rust-port red since 12-20 18:16). CI-PICTURES (9bfa30967, merged locally): the Qt test
thread's panic text now reaches the test; picture asserts name section and case. Cause still
unknown; the next CI run will name it. NOT pushed: a second push needs the user's word
(asked: push once the fix passes locally, or wait). Installed 2.0.7 is running since 13:31.

## 15:00 state

Pushed d31814632 to rust-port (user "Yes"); CI run 50896833250. User 15:00, "approve as
recommended": push test-only fixes and re-run CI until green, at most 2 more pushes;
anything touching program code waits for the user. If CI passes, re-run once to confirm.
Screen Saver Mode in the installed build: started 13:36:53, devices disabled and displays
off 13:38:53 (logs); wake not seen yet (user away).

## 19:07 state (read first after a compaction)

User rules added today (also in memory): no GitHub push or CI until the user says so; rapid
development builds installed for testing, number stays 2.0.7; reusable measuring tools go
into Live Log > Trace as unticked rows (project CLAUDE.md, AGENTS.md, 01 S205).
Done since 15:00 and installed 19:04 (dev build, act/stage2 c3c32c498, local only):
- Xbox output switch + fix 1 (pads unplug on a lower count) + fix 2 (real ViGEmBus check);
  Output Module Setup on the Xbox card opens Xbox Setup (226). Tested live by the user.
- Window speed (D-WINDOW-SPEED-OWNER): AskOnce is the one per-build owner; all slow windows
  moved onto it; follow-ups 227-230 and FU-231 (OSC picker) / FU-232 (claims refresh) fixed;
  Live Log draws once and adds lines during a Run; Live view double-lines bug fixed; three
  new Response Times rows (D-TRACE-RESPONSE-ROWS). Measured: vJoy Viewer 1.9 -> 0.37 s, Live
  Log 2.8 -> 0.23 s, Mapping Editor 1.1 -> 0.49 s (claude/audits/2026-12-21-window-speed).
- Checks: clippy x3 clean; crate tests 5153 + 1369 passed; window audit 8/8; window tests
  445 passed + 1 fixed (Elite folder helper race); living documents updated.
Open: to-do 231 (shim window-tools tests stall beside heavy builds). Nothing pushed.

## 19:33 state (read first after a compaction) — RELEASE 2.0.7 IN PROGRESS

User said "go ahead and release this on github" (lifts the no-push rule for this release);
version 2.0.7 approved ("approve as recommended"). Branch act/stage2 (local), HEAD f6fb4c92c+.
Release steps (RELEASING.md), status:
- [x] 1 version.json = 2.0.7 (2.0.6 is the latest published).
- [x] 2 release-notes/2.0.7.md folded from DRAFT-next, "Released 2026-12-21"; DRAFT-next reset (5e80eba24).
- [x] 3 full map check (MAP-CHECK cf327d688 + MAP-COUNT 1-3: 134 stale line counts fixed); one-time code: none open.
- [ ] FU-SHIM (agent, worktree E:\RustBuild\wt\fu-shim-1221, branch fu-shim-1221): to-do 231, the
      ui_shim window_tools_ffi tests that stall under load (load test announced to the user). When it
      reports: review, merge, it also removes to-do 231.
- [ ] 4-5 one release build (bash /e/RustBuild/stage2-build.sh), crate tests (cargo test --workspace
      --no-fail-fast; cargo test -p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt_base; window
      audit with GREMLIN_WINDOW_AUDIT_EXE=E:/RustBuild/act-stage2-deploy/app/gremlin_app.exe), then the
      installer (bash /e/RustBuild/stage2-inst.sh). Chain script: E:\Claude\claude\s\697978981186\scratchpad\final_chain.sh.
- [ ] 6 install on the user's PC: check `gremlin-ctl state` (unsaved/run; ask before stopping a Run),
      backup to E:\RustBuild\backup-..., `gremlin-ctl program exit save`, silent Setup /VERYSILENT, start
      via explorer.exe; check What's New shows 2.0.7 "Released 2026-12-21".
- [ ] 7 push act/stage2 HEAD to origin rust-port (fast-forward; earlier releases were built from
      rust-port), wait for CI green (gh run watch).
- [ ] 8 gh workflow run release-exe.yml on rust-port with publish ticked (workflow_dispatch input), wait.
- [ ] 9 check the published release (notes, file names carry 2.0.7). 10 draft already reset.
- [ ] after: hand-over + timings rows; memory dev-builds-no-push stays (no push again until told).
Done today since 19:07: FU-232 (vJoy list once per claims refresh), test fixes FX-A/B/C, Elite folder
helper Read Again, docs DOC-LIVE/DOC-NOTES, dev build installed 19:04, windows re-timed (vJoy Viewer
1.9->0.37 s, Live Log 2.8->0.23 s, Mapping Editor 1.1->0.49 s; audit 2026-12-21-window-speed).
User answers this evening: Help about the Device Helper stays as it is (b). Installed program memory:
260 MB private, 26 MB working set while hidden (asked 19:28).
User 19:35 (going to bed): "after the release, install the app on my pc." So order is: FU-SHIM merge -> build/tests/
installer -> push + CI green -> release workflow -> check release -> THEN install (the local installer built from the
released commit; same code). User is asleep: if `gremlin-ctl state` shows a Run on or unsaved changes, do NOT stop it;
hold the install and report.

## 21:20 state — 2.0.7 RELEASED AND INSTALLED (read first after a compaction)
- FU-SHIM (to-do 231) fixed and merged (d2bb529c1 via d03ffd6fb): Qt's off-screen QML file dialog lists folders on a
  low-priority thread that starved under load; dialog tests share one window, the pending test is deterministic, the
  test process runs above normal priority. 11 tests under load 28-91 s -> 7.7-8.0 s. Worktree and branch removed.
- Release checks 19:55-20:14: clippy x3 clean, UI 1369, window audit 8/8, window tests 446/0, installer + manifest 46.
  Unit: control API reference regenerated (08ea8615d); pipe test timed out once under parallel load -> to-do 233.
- Pushed act/stage2 cef49c1cb to rust-port (0a66d21c0..cef49c1cb); CI 50952083509 green (42 min).
- Released: https://github.com/swill008/Gremlin-Platforms/releases/tag/Gremlin-Platforms-R2-2.0.7 (Latest, from
  cef49c1cb; Setup.exe + zip; notes 2.0.7 with summary, 4 sections). Release run 50958630648.
- Installed 21:19 (user 19:35 "after the release, install the app on my pc"): backup E:\RustBuild\backup-2026-12-21-release
  (784 files, identical), exit save, local installer (same program code as the release), started via Explorer, pid 28880,
  helper 28072. What's New shows 2.0.7 with the release summary. Screen Saver Mode had 2 devices off at exit; the new
  start switched both back on (recover at start, S24), both OK.
- No-push rule (dev-builds-no-push) applies again from now: no push until the user says so.
