# REVIEW-DOCS (2026-12-21, read-only, at 98da6da47) — condensed by the lead

Fix list (no behaviour change unless noted):
1. claude/README.md:30 still lists reference/python/ (removed today) — delete/mark the row; check test_docs_index_covers_files.py catches folder paths ending in "/".
2. release-notes: today's visible changes missing — the five Elite picture fixes (underline on the picked tab; vJoy 1 before vJoy 2 in Properties; vJoy rows together in Hardware; Missing devices "present" line; hint "Elite's file keeps its own name."). Second-copy check: invisible (maybe faster start). Needs the user: which file (see 3).
3. Release state inconsistent: 2.0.7.md says "Released 2026-12-20" but no v2.0.7 tag exists; handover says unpublished; todo.md:160 says "published as 2.0.7". USER QUESTION.
4. Program map section 2 whole-file line counts stale after splits: 05:45 control_layout (2,402 → 117), 05:87 Main.qml (2854 → 1,635), 09:41 osc_layout (2395 → 50), 12:29 screen_saver_window (2472 → 49), 08:37 device_pack_window/paths.rs (198 → 141), 14:38 trace.rs (2231 → 465), device_zip.rs (1579 → 460), screen_saver.rs (2053 → 1,009), 10:85 library.rs (3,925 → 547). Many older QML counts 20-60% off (pre-date today).
5. describe.rs → describe/ folder: add a current-owner line on page 14 (14:129 still "describe.rs (1257)").
6. AGENTS.md "Build" misses CI's gremlin_ui/gremlin_ui_shim Qt clippy + test lines and `cargo deny --all-features check licenses advisories bans sources`.
7. 2.0.7.md:88 "Faster changes behind the scenes ... Nothing you see changes" sits under New Features — USER's call (keep/move/drop).
8. claude/plans/README.md: index patches/ and rust-port-j3-gate.flag.
9. Stale records: todo.md:19 item 17 (large files; mostly done now), todo.md:160 item 214 ("published as 2.0.7"), handover:75 (.js → .json), :77/:81 (MCP server's reference/python path; pipe_wire now local), :156 (five differences now fixed), :159 (gen_bridge retired; device_pack tests now a folder), worktree/branch clean-up lines (:4, :29, :37, :54, :94; todo 221).
10. Two new test files not on the map: core/src/wiring/tests/monitor.rs, run_timers.rs (page 14 section 11). Two abbreviated paths: 05:144 hardware_layout.rs, 07:64 app/device_map_world.rs.
Checked fine: all other map paths, all 274 new files but two named on the map, AGENTS.md paths/commands/crates/spec list, the QML-splitting section, indexes, Help text, todo.md counts.
