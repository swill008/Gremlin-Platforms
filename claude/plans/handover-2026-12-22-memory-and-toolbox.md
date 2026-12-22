# Hand-over 2026-12-22 (memory, diagnostics toolbox, QML toolset) — read first after a compaction

Newest state: 05:52. Worktree `E:\RustBuild\wt\act-stage2`, branch act/stage2 (local only; no push until the user says). Installed: 2.0.7 dev of the release, restarted 04:02 (pid 21664).

## What happened tonight (2026-12-22)
- 03:06-03:58 memory audit (9 agents): `claude/audits/2026-12-22-memory/` (README.md, VERIFY.md). Main facts: each Qt Quick window has its own Direct3D 11 device (tool window 40-240 MiB while open); visible idle ~344 MiB (540 on a 5K2K window), tray ~105; ~90 MiB tied to the 16 device modules only when drawn (cause untraced); editor pictures decoded at full size; no growth under 15 min of input.
- SAFETY INCIDENT 03:11-03:50: test copies made from a copied configuration.json used the REAL data folder (cleared logs.txt, rotated logs, 3 fake sticks in library.json, Elite plugin off). Repaired 04:01-04:06 with the user's OK: `claude/audits/2026-12-22-memory/REPAIR.md`; backup of the folder before repair `E:\RustBuild\backup-2026-12-22-incident`. `tools/memory_parts.py` now repoints paths and checks program.paths. Memory note `test-copy-data-paths`.
- Planning studies (not approved, nothing built): `claude/plans/2026-12-22-memory-trace/`, `claude/plans/2026-12-22-diagnostics-tools/`, `claude/plans/2026-12-22-qml-tooling/`. The modules-trace run was stopped at 03:58 (before the fix) and never rerun.
- User rules set tonight (memory): `ask-before-any-study` (never start a study/agent run without a yes; announcing is not asking), `one-stable-list` (one list, same header, rows and order every message).

## The list of record
`claude/plans/2026-12-22-choices.md`, section "THE LIST": one table, header Name | What it does for us | How it's made | Where it's used | Download size | Program impact | Work | Recommended | Status. Status: Build now (31 rows, selected by the user), Future (picked) 38, Future (to decide) 5, Not picked 12. The 15 settings for the Build now rows were approved 05:52 (section "Settings decided"). Spec numbers claimed by the plans: 01 S214-S221, 13 S131-S146.

## Next (waiting for the user)
1. Open question: write the spec text for the 20 program rows in Build now (pages 01, 03, 07, 13) for the user's OK. Not answered yet.
2. Then: one picture (Qt categories row, from a real screenshot) for OK; split table + contract; agents (max 10); one build; checks; picture compare; dev install; PC downloads asked one by one (Qt Creator 381 MB, RenderDoc, VMMap 7.6 MB, RAMMap 0.7 MB, Windows Performance Analyzer, UMDH and GFlags), all on E:.
3. After the build: hidden-window graphics test, trace the modules ~90 MiB, explain the user's copy's extra 70-100 MiB, measure software drawing's processor cost, test the shared device; then fixes through the spec.
