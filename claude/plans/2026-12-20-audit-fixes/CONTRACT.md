# Audit fixes: build contract (2026-12-20)

What to build: RECOMMENDATIONS.md in this folder (Part A as written, Part B all a), Part C as
recommended) plus H4, M19 and the Device Library "Overview" tab label cut off ("Overvi...").
One owner per file. Each agent works in its own worktree `E:\RustBuild\wt\fx-<agent>` on branch
`fx/<agent>`, cut from plugins/base, commits there, and does NOT run cargo (Rust builds go in one
batch; the lead merges and builds). Python and QML-only checks may run (ruff, pytest on unit
tests that need no build).

## Owners
| Agent | Owns (only these files) | Items |
|---|---|---|
| HOST | native/crates/app/src/plugin_host/** , native/crates/core/src/plugins/** , native/crates/ui/src/plugin_bridge.rs, plugins_port.rs, plugins_model.rs, native/crates/app/src/shell/plugin_calls.rs, native/crates/app/src/shell/quit.rs, native/crates/drivers/src (plugin loader files only) | H1, M5, M6, M7, M8, M9, plugin lows; Q1-Q3; `wait_flag` on plugins.enable/disable; plugin events into the notice hub (below) |
| APICORE | native/crates/core/src/control.rs, native/crates/app/src/shell/ctl_calls.rs and ctl_calls/** , window_calls.rs, notices wiring for the events ring, the Run/device/window event emitters (shell/program.rs, shell/mod.rs only where those emitters live) | H2, H3, M11, M12, M18 (key `settled`; `wait_flag` on window.open/close), S28 dropped jobs, S62 events, S65 errors log, wait.until bound, is_read lock order |
| DATA | native/crates/app/src/shell/data_calls.rs, data_calls/** , pack_calls.rs, pack_calls/** , profile_calls.rs, profile_calls/** | M2 (+Q5), M10, Q9, Q10, S68, S69 import, S72 treat_as + names, S73 startup, S111 scripts, `wait_flag` on bindings.* and modes.switch, data lows |
| INFO | native/crates/app/src/shell/device_calls.rs, info_calls.rs, info_calls/** , options_calls.rs, options_calls/** , diag_calls.rs, diag_calls/** , live_calls.rs | M13, M14, info lows, program.ping limit, S91, S96, S97, S101, S103 fields |
| TESTWIN | native/crates/app/src/test_mode.rs, test_mode/** , shell/snapshot_hooks.rs, snapshot_hooks/** , native/crates/ui/src/window_plumbing/** , native/crates/ui_shim/** , qml/SensitivityWindow.qml, test/behaviour/harness.py, test/parity_ui/harness.py (marker file) | M1 (+Q4), M3 (+guard test), M4, test/window lows, Q17 (plugin window context lives in the shim) |
| ELITE | native/crates/plugin_elite/** , plugins/elite-dangerous/** | M15 (+Q7), Q11-Q16, M16 (SnapshotList, MissingDevices), M17, Elite lows |
| QML | qml/DialogHealth.qml, qml/LibraryDetails.qml (M19, Overview tab), qml/FoldingList.qml, qml/HelpMark.qml, qml/DialogSearch.qml, qml/help/plugins.js, plugins/example/** , native/crates/ui/tests/plugins_qml_guard.rs (and the other QML guard that exempts DialogSearch) | M16 (Health), M19, Overview tab, FoldingList, Q20, "grayed out", example JSON.parse |
| CTL | native/crates/ctl/** , tools/gremlin_mcp/server.py, test/unit/test_gremlin_mcp.py | S83/S113 gremlin-ctl commands (batch <file>, trace read, support bundle, ping, help get/search); MCP tools for new arguments (wait, treat_as, renamed names) |
| PIPE | the pipe server (find it: core/os_win pipe files), reference/python/gremlin/pipe_wire.py, tools/gremlin_mcp/mcp_ctl_client.py, a new load test | H4 |
| DOCS | claude/program-map/*.md, claude/glossary.md, claude/decisions.md, qml/help/*.js except plugins.js... (see note) , claude/todo.md | Spec changes for every approved choice and Part C, map sections 2/10/11/12, decisions entry D-AUDIT-FIXES-2026-12-20, Help text for changed behaviour |
Note: qml/help/plugins.js belongs to QML ("grayed out"); DOCS sends Help changes for plugins.js to the lead.

## Shared names (fixed now so everyone can work at once)
- Wait flag: `CallSpec::wait_flag()` (core control.rs, exists). APICORE changes the answer key from `idle` to `settled` (S64: `{settled: false}` when the wait ran out). Owners just add `.wait_flag()`.
- Events ring: the ring follows the NoticeHub. New event kinds are published as notices on the hub with these topic names; APICORE makes the ring keep them: `runStarted`, `runStopped`, `devicePlugged`, `deviceUnplugged`, `windowOpened`, `windowClosed` (APICORE emits these), `pluginEnabled`, `pluginDisabled`, `pluginNotAnswering`, `pluginNotice` (HOST emits these, data `{id, name}` plus `text` for a notice). Ring keys stay `n`/`t_ms` (spec changes to them).
- Test-home marker (Q4): file `gremlin-test-home.marker` in the temporary USERPROFILE root, created by the harnesses; snapshots refuse without it.
- `settled` answer, `treat_as`, new gremlin-ctl commands: CTL reads the CallSpecs DATA/INFO/APICORE write; argument names as in Part C (code names).

## Rules for every agent
Change control (spec first; DOCS writes the spec text, owners code to RECOMMENDATIONS + this contract); `Spec:` line in each commit; no temporary code without TMP-n; delete code made unused; time via gremlin_core::clock; threads via the program's helpers with bounded waits; every new test fails on the old code (say why in the report); never find / ls -R / grep -r from / or a whole drive; files on E: only; no artifacts; pipe shell commands through tools/agent_log.py <AGENT>.
