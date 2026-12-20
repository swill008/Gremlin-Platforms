# Build contract: control API batch 1 (approved list + Tier 1), 2026-12-19

Approved: PROPOSAL.md (all), answers at its end ("all as recommended except: 2b"). Studies beside this file: `study-core.md`, `study-data.md`, `study-win.md`, `gaps-*.md` — read the one for your area first. Spec: claude/program-map/13-*.md (control API).

Base: `plugins/base` at this file's commit. Each agent: worktree `E:\RustBuild\wt\a-<name>`, branch `a/<name>`; commit there; no cargo (batch build by the lead).

## Owners

| Agent | Model | Owns | Commands |
|---|---|---|---|
| C1 CONTROL | Opus | `core/src/control.rs`, `app/src/shell/ctl_calls.rs`, `app/src/shell/program.rs` (registration block only) | waits that don't block other calls (1a); program.exit / restart (refused in test mode) / version / paths; events.tail; wait.until; wait.idle; a `wait: true` flag on calls; api.batch; log.mark; log.since; errors.list folded into the existing log call (5a). Calls `plugin_calls::register`, `data_calls::register`, `info_calls::register`, `live_calls::register` (the other agents' functions, same signature as the existing register functions) |
| C2 TESTMODE | Opus | `app/src/test_mode.rs`, `core/src/clock.rs`, test-mode files it names | test.clock.set (a wall-clock offset; advance stays test.step_clock), test.snapshot / test.restore (test home only), the approved input.inject / device fakes / dialog answer / outputs as extensions of test.send_input, test.plug/unplug, test.answer_dialog, test.read_outputs |
| C3 PLUGINS | Sonnet | new `app/src/shell/plugin_calls.rs` | plugins.list, enable (needs `confirm: true`, 2b) / disable, call (enabled plugins only; plans that write files are not applied), notices / dismiss, snapshots, events |
| C4 PROFILE | Opus | new `app/src/shell/data_calls.rs`, new `app/src/api_journal.rs`, the binding builder shared with `app/src/plugin_host/apply.rs` (move the builder to a shared place; Applier keeps working) | profile.state, profile.get, profile.export / import (8a), undo / redo with `scope` + undo.list (7a), bindings.list / get / add / set / remove / move, actions.types, modes.list / switch (check the name) |
| C5 INFO | Sonnet | new `app/src/shell/info_calls.rs` | health.list, history.list / restore (refuse entries touching the control switch), search.query, library.list / get / apply (`confirm: true`), modules.get, settings.get / flush, drivers.status, osc.send (test mode only) / osc.recent |
| C6 LIVE | Sonnet | new `app/src/shell/live_calls.rs`, the outputs ring where outputs live (study-data names it) | vjoy.read, inputs.read, outputs.recent (off until asked, 4a), outputs.held, outputs.release_all (`confirm: true`), input.simulate (normal mode while a profile runs; never hardware, 3a), run.pause / resume |
| C7 WINDOW | Sonnet | `ui/src/window_plumbing/tools.rs` (+ tests), `ui_shim` window_tools.cpp / header / ffi, `app/src/shell/window_calls.rs` | window.popups, menu.read, window.errors, window.wait (API-thread loop of short main-thread hops, bounded ~30 s), window.find, window.scroll, window.close_all, window.screenshot `item`, animations off in test mode |
| C8 CLIENTS | Sonnet | `native/crates/ctl/src/{cli,help}.rs` + fixtures, `tools/gremlin_mcp/server.py` + its test, new guard `native/crates/app/tests/control_api_guard.rs` | every new call reachable via `gremlin-ctl call`; first-class CLI words for program.exit, plugins.list, wait.until; MCP tools for the general calls; a guard: every registered call is on page 13 and (non-test) in the MCP server |
| C9 HARNESS | Sonnet | `test/parity_ui/{harness,wtools}.py` and the test files they list | switch helpers to the new calls (window.wait, wait.idle, window.popups, settings.get, profile.get …) replacing sleeps and file reads; keep a fallback only where a call can't help; new end-to-end tests for the API calls |
| C10 DOCS | Sonnet | `claude/program-map/13-*.md` (+ pages the calls touch), map README, decisions, glossary, `docs/` control API guide if any | spec statements for every new call with its safety class; decision D-CONTROL-API-1 with the user's words |

## Rules for every call
- JSON in / JSON out like the existing calls; errors with a code. Read calls are plain; write calls keep the program's own safety (Undo where it exists, never overwrite unsaved work silently, confirm flags as listed). test.* only registered in test mode. Everything behind "Allow control from other programs".
- Calls that touch the profile run on the main thread (study-data); waits loop on the API thread with short main-thread hops and real time; nothing blocks other callers (1a).
- Tests fail on the old code (say why). Spec line on every program commit. No temporary code without TMP-n. Never `find`/`ls -R`/`grep -r`/`du`/`tree` from a root (vJoy blue screen); files on E:; log through `tools/agent_log.py <NAME>`; no artifacts; report start/end time.
