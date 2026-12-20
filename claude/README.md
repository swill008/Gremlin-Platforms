# Gremlin-Platforms documents

This is the single list of the program's documents. When a document is added, list it here (the guard test `test/unit/test_docs_index_covers_files.py` fails otherwise). A folder named with a trailing slash covers every file under it.

## Start here and rules

| Document | What it is |
|---|---|
| `.claude/CLAUDE.md` | The project rules for Claude sessions: change control, the working standard, agents, tests and timings. |
| `AGENTS.md` | Coding standards, style rules and architecture patterns. |
| `claude/system-maps.md` | The plan for the program map and "How we work". |
| `claude/README.md` | This index of every document. |
| `claude/writing-guide.md` | APPROVED 2026-12-18: how screen text, Help and What's New are written (voice, method, sentences, before/after pairs). Replaced the old Help style file (deleted 2026-12-18) and the voice, length and words parts of `claude/plans/help-style-guide.md`. |

## The approved spec and map

| Document | What it is |
|---|---|
| `claude/program-map/` | The approved spec, one page per subsystem (section 8 statements and section 12 decisions). Its own `claude/program-map/README.md` lists the pages and counts. |
| `claude/decisions.md` | The record of every decision the user has made about how the program should behave. |
| `claude/glossary.md` | The words used on screen. UI text follows it. |
| `claude/control-api-reference.md` | The control API reference: every call (gremlin-ctl and MCP) with its arguments, answer, example and spec lines. Made by `tools/control_api_reference.py` from the program's own `help` list, saved in `claude/control-api-help.json`; never edited by hand. `test/unit/test_control_api_reference.py` fails when it is stale. Refreshed before every release. |
| `claude/control-api-help.json` | The program's `help` list (test mode, so the `test.*` calls too) that the control API reference is made from. |

## Living records

| Document | What it is |
|---|---|
| `claude/todo.md` | The to-do list. |
| `claude/timings.md` | The timing table; every time quoted to the user comes from it. |
| `claude/plans/` | Plans, contracts and briefs. Its own `claude/plans/README.md` lists them. |
| `claude/audits/` | Audits and studies. Its own `claude/audits/README.md` lists them. |
| `release-notes/` | One notes file per release (also shown in the program's What's New window). |
| `reference/python/` | The frozen Python reference (264 files, plain copies of `gremlin/`, `action_plugins/`, `dill/`, `vjoy/`, `vigem/` and `gremlin_device_helper.py`, listed in `reference/python/FILES.txt`): what the golden generators in `test/golden_files/` and the frozen tests import, so every golden stays reproducible after the J3 gate deletes the hybrid (D-J3-GATE-2026-12-13 answer 1). Generators run with `PYTHONPATH=reference/python`; pytest has it on its path (`pyproject.toml`). |

## User-facing

| Document | What it is |
|---|---|
| `README.md` | The root readme for people using the program. |
| `RELEASING.md` | The manual steps for making a release (D-REL-RECOMP-STYLE). |
| `CHANGELOG.md` | Points to the GitHub Releases page and the What's New window for every release's notes. |
| `qml/help/` | The in-program Help text, one file per topic. |
| `release-notes/` | The source of the in-program What's New window and the "Updated" banner: `native/crates/ui/src/backends/whats_new.rs` reads the `release-notes/<version>.md` files. |

## History (not current)

Finished or replaced records. They are kept where they are and are not kept up to date.

| Document | What it is |
|---|---|
| `claude/gap-list.md` | The Stage 0 gap list (built 2026-10-06 from the nine approved spec pages); replaced by the gaps in section 10 of each program-map page. |
| `claude/catchup-batch2-rules.md` | Rules for every agent in catch-up batch 2 (one-time catch-up). |
| `claude/catchup-batch3-rules.md` | Rules for every agent in catch-up batch 3 (one-time catch-up). |
| `claude/catchup-test-plan.md` | The test plans, one section per catch-up batch; the final test plan was built from them. |
| `claude/final-phase-rules.md` | Rules for every agent in the final catch-up phase (building the full test plan and the missing tests). |
| `claude/final-fix-rules.md` | Rules for every agent in the final phase fix round. |
| `claude/final-test-plan/` | The full test plan, one file per spec page, with the findings file. |
| `claude/test-plan.md` | The first full functional test plan (draft, 2026-09-30), built from a code inventory of every screen and menu; superseded by `claude/final-test-plan/`. |
| `claude/hands-on-results/` | Results of the hands-on checks, one file per spec page. |
| `claude/progress/` | The catch-up progress page. |
| `claude/drafts/` | Early spec drafts (device folders, background planes) and the Screen Saver Mode mock-up. |
| `claude/archive/` | The two archived trackers (2026-10-10 and 2026-11-21), kept as a record. |
| `claude/grok-history-handoff.md` | The handoff from the earlier Grok project history (as of 2026-09-30); marked archived in the file itself. |
| `claude/history-notes.md` | Program-wide history notes and design (2026-10-05), written before audits 2 and 3. |
| `grok_rules.md` | The standing rules from the earlier Grok project (2026-09, written for the old repository name); no longer read: `AGENTS.md` stopped pointing to it on 2026-12-11. Kept as history. |
