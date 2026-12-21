# REVIEW-UNUSED (2026-12-21, read-only) — condensed by the lead

Data nothing reads (46 files):
- test/fixtures/scripts/ (21 files, whole folder) + the two `_SCRIPT_FIXTURES` exclusions (test_child_env_keeps_guards.py:165, test_children_use_proc_tree.py:126).
- test/golden_files top level (10): activity_log_expected, config_facade_expected, history_facade_expected, logical_file_facade_expected, module_folders_expected, module_pictures_expected, modules_backend_expected, notice_order, osc_feedback_python_steps, osc_files_facade_expected (.json).
- core device_pack/testdata new1_profile.xml, new2_profile.xml, new1_undone.xml, new2_undone.xml (read by no test — delete, or add the compare asserts they were meant for).
- core profile_model/testdata/load_raw_xml.xml.
- test/unit/xml: action_description_simple, action_run_command_simple, action_tts_simple, profile_for_analysis, profile_invalid (.xml); test/unit/qml MenusHarness.qml + MenuSamples.qml; test/unit/fixtures/icon_large.png.
- test/golden_files/stores/samples modules/osc/device.json, history/files/3d997c97….png.
Cargo: ui `thiserror` unused (ui/Cargo.toml:39); workspace windows feature Win32_Graphics_Gdi maybe unused (try).
gh_page images concepts_small.png, vjoy_init_tab.png unreferenced (web site; low).
tools/pyright_baseline.json: 131 stale groups (82 deleted files) → `--update` at the end.
tools/osc_send.py, collect_licences.py, vm-test/ documented nowhere live (optional doc line).
test/golden_files/README.md stale (rewrite as file → Rust test that reads it).
test_times.json missing test/qml/test_qml_pieces.py, test/unit/test_elite_picture_fixes.py.
Fine: all other data, all gfx/QML/JS, tools, root files, test helpers; no vacuous Python tests.
