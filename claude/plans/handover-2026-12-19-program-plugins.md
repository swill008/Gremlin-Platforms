# Handover: program plugins (2026-12-19, updated about 08:25)

## State
- Step 1 is BUILT on branch `plugins/base` (worktree `E:\RustBuild\wt\plg-merge`), cut from rust-port after the Library configurations merge. Local only: not merged into rust-port, not pushed, not installed. Built and deployed to `E:\RustBuild\plg-deploy` (app + res) for tests only.
- Approved by the user 2026-12-19: the spec ("approve as recommended", SPEC.md part D all a) and "go ahead without it" (the Map to vJoy editor without a picture). Earlier answers: 2a (the plugin ticks the vJoy output and says so), 1b (Map to vJoy presses a hat direction from a button) and "include the half axis command too".
- Spec: `claude/program-map/15-plugins.md` (S1-S21 built, S22-S27 step 2 not built), 05 S185-S186, 06 S195; decisions D-PROGRAM-PLUGINS, D-VJOY-BUTTON-HAT-AXIS.
- Plan papers in `claude/plans/2026-12-19-program-plugins/`: DESIGN.md, SPEC.md, CONTRACT.md (the build contract), code/ (the code study), STUDY.md, drawings/.
- The planning session's chat: `C:\Users\Stacie\.claude\projects\E--Users-Stacie-Documents-GitHub-Gremlin-Platforms\ce70103a-1e4a-458f-b691-db19965c6cfa.jsonl`.

## Checks done (2026-12-19)
- Rust: fmt, clippy -D warnings, every crate's tests: all pass.
- Python: lint (pyright baseline: no new errors in this batch's files; 20 new in `test/unit/test_library_window_pages.py` were already on rust-port), 1852 unit and QML tests pass.
- Window audit (with `plugins.window`): pass. All window tests (190, including the new `test/parity_ui/test_plugins_window.py`): pass, 4 xfail as before.
- Look: screenshots of the Plugins window, the turn-on question and the Elite window (1400x900) against drawings 1-4: match, except the turn-on question's look (PLG-TURN-ON-LOOK).

## Waiting for the user
1. The Elite command catalogue download (EliteIntel's ActionCatalog.json, GPL-3.0); then run `tools/elite_catalog_to_table.py` and check its field names against the real file (PLG-CATALOGUE).
2. Adding `plugins/` to the program folders in `.claude/CLAUDE.md` rule 5 (the guard test already has it).
3. Trying it, then the merge into rust-port and the install (no install without the user's word).
4. The in-game checks before step 2 (PLG-INGAME).
5. The turn-on question: the program's red question box, or drawing 2's amber box and blue Cancel (PLG-TURN-ON-LOOK).

## Open gaps (page 15 section 10)
PLG-CATALOGUE, PLG-INGAME, PLG-STEP2, PLG-HELPTXT, PLG-AREA-GUESS, PLG-TURN-ON-LOOK, PLG-MODE; note PLG-GEN-BRIDGE. Window test W15 in `claude/plans/rust-port-window-tests.md` (no API call for a plugin call from outside its window).

## Clean-up after the merge
Agent worktrees `E:\RustBuild\wt\plg-*` (ffi, core, host, qml, elite, eliteui, example, vjoy, link, docs, fix, e2e) and their `plg/*` branches; `plg-merge` once merged; the `E:\RustBuild\wt\plugins-study` worktree and `plan/program-plugins` (already merged into rust-port).
