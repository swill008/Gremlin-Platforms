# AUDIT-GAPS-B (pages 06, 07, 08, 09) — 2026-12-21, read-only, condensed by the lead

REAL, ranked (user-visible first):
1. 07 G38: Ctrl+Z/Y, Ctrl+L, Ctrl+G, Ctrl+D, Ctrl+B not gated by typing (DeviceMapStatusBar.qml:120-180, :232-238; helper DeviceMapCommandMenus.qml keyOk) — renaming a chip can change the map. Small, behaviour change, ~0.5 h.
2. 07 G33: Leader menu lacks Convert Spine / Delete Spine (rig_menu.js:441,:450 only); "Done Editing Group" not in S134. Small, ~1 h.
3. 07 G51: side-panel widths × Style.dp(1) wrong at 150/175% (DialogDeviceMappingEditor.qml:1019,:1035). Small, ~0.5-1 h.
4. 06 THR-QUICK-STOP: status flickers on quick Stop/Run/Stop (backend.rs:495,:502,:530). Cosmetic, ~1 h.
5. 09 G-OSC65: Xbox writes not traced (output_write.rs:405-445). ~2 h.
6. 09 G-OSC25: numeric feedback row on a mode name sends text — needs a decision.
7. 08 AU-64 part: export file name ignores alias/twin name (DialogDevicePack.qml:873-884; device_pack_model.rs:40). ~1 h.
8. 07 G55: Width/Height link not remembered (VkbRigEditor.qml:157). ~1 h.
9. 07 G52 band-select 4 px in map pixels (RigPointerArea.qml:573); G62 cursor ignores skew (:714-720). Small.
10. 07 G57, G58, G60, G61: skew/snap differences — decision (build or accept).
11. 07 SH1-3 planned shapes — feature decisions.
12. 07 G12 (two label producers: device_map/chips.rs vs labels.rs), G13 (page size 32000×18000 in 5 places), G8 (three device-photo writers) — maintainability, 1-3 h each.
13. 06 UP-VJOY-CHECKS — being fixed now (GAP-VJOY).
14. 07 G68, G69, G70 missing tests (~2 h).
15. 08 #12 History first read on the UI thread — measure first.
16. 09 `listenForInput` dead (osc_device_model_qt.rs:138,:494) — delete.
17. 09 OSC-LAST-SEEN-UPTIME-TEST-MODE — check.
18. 08 stale "S84c" comment (DialogDevicePack.qml:853); pack temp folder clean-up at start-up.
19. Design: 08 #22 two Undo Import systems (6-10 h or accept), 09 G-OSC24 10 ms feedback poll, 08 "nothing owns" clean-ups, 09 G-OSC18 OSC claim boxes (decision).
CLOSE (FIXED/GONE): 06 MAIN-RUN, G19, G20, UP-SOUND-CANCEL (fix its test tag), UP-LD-VALIDTYPES, J2W1A-XBOX-DELETE-PORT, gripe batch 1 note (rewrite S191), AU-119, AU-74; 07 G29, AU-119; 08 #43 (+ probably #44 after a Send+Sync check); 09 OSC-MACRO-HOP (after one check), tracker lines B15 B16 B17 APP4 APP11 APP13 AU-67, RUST-SOUND-DIFFS, discovery differences (accepted).
UNVERIFIED (hands-on / decision): KEEPALIVE-OPTION, DRV-2 (fix .py names), TRACE-ADDITIONS-06, G50, G54, G56, G59, G63, G65, G70, AU-56/G7, G6, gripes 71/73/74, #44, pack temp folder, G-OSC18.
