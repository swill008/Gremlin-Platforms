# AUDIT-GAPS-A (pages 01-05, 15) — 2026-12-21, read-only, condensed by the lead

REAL, ranked:
1. 15 PLG-MODE: a plugin binding lands in the profile's first mode, not the mode on screen (app/src/plugin_host/program.rs:332 `current_mode: || None`; owner shell/data_calls/helpers.rs:51 shown_mode). Small, behaviour change, ~1 h.
2. 03 #42: Remove Image can leave the picture file behind (device_image.rs:371-390 → module_pictures.rs:886-889 skips a locked file; only Undo retries). Small, ~1 h.
3. 03 #48: card size limits ignore UI scale (StatusCard.qml:600-603 raw px; StatusPage.qml:805 saves scaled). Small-medium, behaviour change at ≠100%, ~1-2 h.
4. 15 PLG-CONFLICT-EXPECTED: Conflicts tab layout unfinished (kind/context). ~1-2 h.
5. 03 #22 / 09 G-OSC18: OSC claim boxes do nothing at Run — DECISION (hide boxes or make them count).
6. 02/03 AU-58: OSC empty-state text is the stick text (DialogConfigureModule.qml:787-789). Text, ~15 min.
7. 01 TRACE-HINT-OSC: hint text omits OSC (LiveLogTrace.qml:651-653). Text, ~15 min.
8. 02 TW-TWIN-NAME: Input Tester shows the numbered twin name as the Windows name (input_tester_link.rs:503). ~30 min.
9. 04 #22: Undo Delete Mode may restore an old Change Mode target (modes.rs:444-450) — failing test first. ~2 h.
10. 15 PLG-WRITES-FOLDER: a typed Elite folder isn't writable — DECISION. ~2-4 h.
11. 02 AUD-THREADS-09: rare stale stop_watch in the tester link (input_tester_link.rs:799-808). ~30 min.
12. 01 RESPONSE-TIMES-NOT-TIMED: missing trace steps (trace_response.rs STEPS). ~1-2 h.
13. 15 tools/elite_catalog_to_table.py would drop the 19 hand-added commands. ~1 h.
14. Decisions: PLG-AREA-GUESS, PLG-NOTICES-HEALTH-COUNT, 01 Q12 configChanged meaning, 03 gripe 70, 05 gripe 101 slips.
15. Clean-ups: core wiring/state.rs:157 set_switched test-only; PLG-HELPTXT (needs Help.txt or reword s11); 05 R11c (settle with a test).
CLOSE (FIXED): 02 S40 decision row ("Not built yet" → built); 03 J1-D2, MOD-PICS-LEFT; 04 MAIN-RUN rename/drop; 05 SENSITIVITY-RUST-BACKEND; 15 PLG-AUDIT-FIXES after adding test names (s11 line 277).
RETIRE (GONE/accepted): 01 WINDOWS-LARGER-THAN-SCREEN, WINDOW-PLUMBING-SMALL-DIFFERENCES, J2W1A-LOG-TRACEBACK, J1-I-DIFF-PROXY, K1-K21 block, PYSIDE-WRAPPERS, AU-119, AU-74, C4, C19; 02 G6, H1, DEV12, the Python-named untested list (rewrite for Rust); 04 Python "things nothing owns"; 05 actionLabel None, C9; 15 PLG-GEN-BRIDGE.
HANDS-ON (user's PC/game): 01 tray monitor reconnect, WINDOW-BLANK, START-MINIMIZED, DRV-1; 02 *-HANDS-ON rows, SWITCHED-ON-LIVE, G13, B5, APP5/APP13; 03 #44, AU-56; 04 #0 + 4 checks; 05 AXIS-SENSITIVITY-LIVE, RESPONSE-CURVE-END-POINTS-STOP; 15 PLG-INGAME, PLG-STICK-NAMES, PLG-ELITE-REWRITE, PLG-BINDLOG-WORDING.
