# Handover: program plugins (2026-12-19, updated about 16:30)

## State
- Step 1 is BUILT on branch `plugins/base` (worktree `E:\RustBuild\wt\plg-merge`), cut from rust-port after the Library configurations merge. Local only: not merged into rust-port, not pushed, not installed. Built and deployed to `E:\RustBuild\plg-deploy` (app + res) for tests only.
- Approved by the user 2026-12-19: the spec ("approve as recommended", SPEC.md part D all a) and "go ahead without it" (the Map to vJoy editor without a picture). Earlier answers: 2a (the plugin ticks the vJoy output and says so), 1b (Map to vJoy presses a hat direction from a button) and "include the half axis command too".
- Afternoon of 2026-12-19 (user back):
  - "1, ok": the Elite command table is made from EliteIntel's ActionCatalog.json (422 commands in 35 groups; data from ED:Bindings, MIT, `licenses/edbindings.txt`). PLG-CATALOGUE closed. Commit fc255c2d9.
  - "2, ok": `plugins/` added to rule 5 of `.claude/CLAUDE.md`. Same commit.
  - Wording: a plugin is **enabled** / **disabled** (D-PLUGINS-ENABLE-WORD; "ok, thats approved"): buttons Enable / Disable, the question "Enable “<name>”?" with the button Enable, the program's messages and History ("Plugin <name> enabled"). The state shown stays On / Off (lead's small decision). Changed in QML, Help, the guide, the release notes draft, the glossary, page 15, decisions, and four Rust messages (so a rebuild).
- Spec: `claude/program-map/15-plugins.md` (S1-S21 built, S22-S27 step 2 not built), 05 S185-S186, 06 S195; decisions D-PROGRAM-PLUGINS, D-VJOY-BUTTON-HAT-AXIS, D-PLUGINS-ENABLE-WORD.
- Plan papers in `claude/plans/2026-12-19-program-plugins/`: DESIGN.md, SPEC.md, CONTRACT.md (the build contract), code/ (the code study), STUDY.md, drawings/.
- The planning session's chat: `C:\Users\Stacie\.claude\projects\E--Users-Stacie-Documents-GitHub-Gremlin-Platforms\ce70103a-1e4a-458f-b691-db19965c6cfa.jsonl`.

## Checks done (2026-12-19)
- Morning, whole step 1: Rust fmt, clippy -D warnings, every crate's tests: all pass. Python lint (no new errors in this batch's files; the 20 in `test/unit/test_library_window_pages.py` were already on rust-port), 1852 unit and QML tests pass. Window audit pass; all window tests (190) pass, 4 xfail as before.
- Look: screenshots of the Plugins window, the turn-on question and the Elite window (1400x900) against drawings 1-4: match, except the question's look (PLG-TURN-ON-LOOK).
- Afternoon: Elite plugin tests (25) and plugins window tests (10) pass with the new table. After the Enable wording change: rebuilt and redeployed; plugins and Help window tests 26, core plugin tests 43, app plugin tests 12, guard tests 11 pass; fmt clean; no new lint errors.

## Waiting for the user
1. Trying it (the test copy is `E:\RustBuild\plg-deploy\app`), then the merge into rust-port and the install (no install without the user's word).
2. The in-game checks before step 2 (PLG-INGAME).

The Enable question keeps the program's usual question box (user, 2026-12-19: "keep the usual question box"; PLG-TURN-ON-LOOK closed). The user is trying the test copy (`E:\RustBuild\plg-deploy\Start-Gremlin-plugins-test.cmd`, which sets GREMLIN_RESOURCE_DIR to `plg-deploy\res`).

## Open gaps (page 15 section 10)
PLG-INGAME, PLG-STEP2, PLG-HELPTXT, PLG-AREA-GUESS, PLG-MODE; note PLG-GEN-BRIDGE. Window test W15 in `claude/plans/rust-port-window-tests.md` (no API call for a plugin call from outside its window).

## Clean-up after the merge
Agent worktrees `E:\RustBuild\wt\plg-*` (ffi, core, host, qml, elite, eliteui, example, vjoy, link, docs, fix, e2e) and their `plg/*` branches; `plg-merge` once merged; the `E:\RustBuild\wt\plugins-study` worktree and `plan/program-plugins` (already merged into rust-port); the download folder `E:\RustBuild\dl-eliteintel`.
