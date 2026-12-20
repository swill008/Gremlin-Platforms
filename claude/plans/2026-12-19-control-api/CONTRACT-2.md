# Build contract: control API batch 2 (Tier 2), 2026-12-19

Approved: PROPOSAL.md Tier 2 and the batch 2 answers at its end ("all as recommended"). Studies: study2-diag.md, study2-dev.md, study2-data.md (read yours first). Batch 1 (CONTRACT-1.md) is merged: follow its patterns (shell/*_calls.rs with register(api, ...), CallSpec .main_thread() .reads() .waits() .wait_flag(), safety classes, confirm flags, test.* and test-mode-only calls registered in test mode only, the API journal for Undo).

Base: plugins/base at this file's commit. Worktrees E:\RustBuild\wt\b-<name>, branches b/<name>; commit there; no cargo.

| Agent | Model | Owns | Calls |
|---|---|---|---|
| D1 DIAG | Sonnet | new app/src/shell/diag_calls.rs; core/src/trace.rs (a running line number), core/src/threads.rs (Registry::list), the watchdog accessor | trace.read, trace.set (no History, 13a), trace.controls, perf.response (Response Times as data), perf.latency (press-to-output with input.simulate + the outputs ring, 9a), threads.list (input + window beats, 14a), program.ping, support.bundle (10a), updates.status (never install or check), whatsnew.list / get |
| D2 OPTHELP | Sonnet | core/src/config.rs (Entry keeps its default, 11a), new app/src/shell/options_calls.rs, a ui_shim help dump (C++ + ffi + header) | options.changed, help.get, help.search (12a) |
| D3 DEVICES | Sonnet | new app/src/shell/device_calls.rs, app/src/test_mode.rs (Engine::rescan_devices only), app/src/shell/info_calls.rs (extend modules.get only), app/src/shell/ctl_calls.rs (the two back doors only, 6a) | claims.list, module.set (one History entry), calibration.get / set / save (8a), hidhide.state (read, 5a), devices.info, devices.rescan, ssm.status, ssm.test (test mode only, 7a) |
| D4 PACKLIB | Sonnet | app/src/shell/info_calls/library.rs, new app/src/shell/pack_calls.rs, data_calls' undo scope `pack` hook (tell D5 the one line) | device.export (busy while the Export window is open, 3a), device.import (preview unless confirm, 1a; undo scope pack), library.save / copy / swap (preview unless confirm; refused while running) |
| D5 PROFILE2 | Sonnet | app/src/shell/data_calls.rs (+tests), app/src/api_journal.rs (a settings step), scripts_wiring handle | profile.settings (get/set with Undo), scripts.list, scripts.set add/remove (confirm, 2a), modes.add / rename / remove (confirm with bindings, 4a; pre-checks; the journal's mode names after a rename) |
| D6 LIVE2 | Sonnet | app/src/shell/live_calls.rs | logical.read, xbox.pads, xbox.read (read only; never probe or plug) |
| D7 CLIENTS2 | Sonnet | ctl cli/help + fixtures, tools/gremlin_mcp/server.py + test, app/tests/control_api_guard.rs | MCP tools for the general new calls; check batch 1's MCP argument names against the real CallSpecs and fix; guard stays green |
| D8 DOCS2 | Sonnet | claude/program-map/13-control-api.md (+ pages touched), map README, decisions.md | spec statements for every new call with its class; D-CONTROL-API-2 with the user's words; test tags in the `rs:` form naming tests as built |
| D9 TESTS2 | Sonnet | test/parity_ui/test_control_api.py (and a new test_control_api_2.py) | end-to-end tests per group |

Rules as CONTRACT-1 (tests fail on old code; Spec lines; no temporary code; never find/ls -R/grep -r/du/tree from a root; files on E:; agent_log; no artifacts; report start/end time).
