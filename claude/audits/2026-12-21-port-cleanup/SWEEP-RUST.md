# SWEEP-RUST: port clean-up audit of `native/` (read-only)

Tree: `E:\RustBuild\wt\act-stage2` (branch act/stage2, HEAD 09b0c4090 at start).
Started 04:44, ended 04:52 (clock of this PC as `date +%H:%M` gave it).
Scope: every crate under `native/crates`, `native/Cargo.toml`, `build_support`, `plugin_abi`,
the C++ headers and sources. No file was changed; no cargo was run.
In-flight work left out: gen_bridge.py, device_pack describe/tests splits, Main.qml /
DialogDeviceMappingEditor.qml moves, `actions/src/validity.rs` + `actions/tests/registry.rs`
(the only two `reference/python` readers left: validity.rs:699, registry.rs:17),
test_installer_drivers.py, program-map tags, the pyproject dependency check.

Method: pattern scans over every tracked file (counts below are line counts), a heuristic
"pub fn with no user outside its own file and tests" scan (147 candidates, the ones below were
confirmed by grep), a brace-matching scan for functions over 300 lines, and reading each
finding's code. The `scripting` crate embeds a real Python for user scripts (pyo3); its Python
words are the feature, not leftovers, and are left out of the counts unless named.

## Summary counts

| Group | Count | Recommendation |
|---|---|---|
| A. Port-only code that can go | 16 items (about 40 functions/branches) | remove (3 need a spec check first) |
| B. Python-shaped and user-visible | 10 items | keep unless the user wants to change them |
| C. Python-emulation layer + duplicated helpers | 6 core modules (4,399 lines) + 17 helper families, about 100 copies | consolidate on `gremlin_core` |
| D. Docs/comments pointing at retired Python | about 1,900 lines name a `.py`; 211 say "made/written by X.py"; 205 production lines say the hybrid still exists | reword the 205 wrong statements and the 211 "made by" lines; leave plain history |
| E. Dead code, allows, TMP comments | 17 zero-use pub fns, 13 stale `allow(dead_code)`, 1 dummy fn, 15 allow reasons naming "J3 / the switch", 0 TEMP (TMP-n) comments | remove / reword |
| F. Tests that only checked Python parity | 0 tests with no Rust meaning; 5 tests of dead code; 20 parity/vs_python files with stale headers; 815 test names say "python" | remove the 5 with their code; reword headers |
| G. Other maintainability | 8 functions over 300 lines; 2 `Clipboard` traits + 3 adapters | split when touched |

## A. Port-only code (remove)

Code that exists only for the old Python program, a Python-run copy of it, or the hybrid
(PyO3 extension, deleted at GATE-DEL 2026-12-13).

1. `native/crates/os_win/src/instance_win.rs:66` `GREMLIN_EXE_NAMES` holds `"joystick_gremlin.exe"`, the old Python build's exe name (the Rust exe is `gremlin_platforms.exe`, `tools/package_native.py:83`).
2. `native/crates/os_win/src/instance_win.rs:499-520` `command_line_query`: a PowerShell scan (bounded 4 s) for `python.exe`/`pythonw.exe` running `joystick_gremlin.py`; doc at :18-21. Caller `native/crates/app/src/shell/instance.rs:138-163` (`command_line_pids`, the `python.exe` branch of `windows`). Second-instance detection of a Python copy. **Behaviour change: check spec 01 (second instance) first.**
3. `native/crates/core/src/screen_saver/disabler.rs:72-80` `HelperProgram::Script { python, script }` (Python "from source") and :98-101 its branch; :109-121 `connects_itself` (Python `_connects_itself`, venv python.exe rule) has no caller outside tests; `native/crates/os_win/src/screen_saver_win.rs:2033` `own` is always true, so the `_ => None` arm is dead.
4. `native/crates/input_tester/src/state.rs:38` `SOURCE_NOTE` ("Running from source: HidHide sees python.exe ..."), :93 `from_source` (always `false`, `app.rs:74`), :107-114 `restart_args`'s from-source branch, :1043-1044 the note's use.
5. Model makers "for Python" with no caller (the PyO3 extension called them): `native/crates/ui/src/options_window_model.rs:889-935` (six `new_*_address`), `native/crates/ui/src/hardware_profile_model.rs:54-56` + :494-497 with C++ `gremlin_ui_new_hardware_profile` (`ui/include/gremlin_ui_device_map.h:50`, `ui/src/device_map_live.cpp`), `native/crates/ui/src/axis_series_model.rs:260`, `device_list_model.rs:296`, `device_model.rs:357`, `logical_selector_model.rs:293`, and `control_layout_model.rs:307-318` (doc: "any page made from Python"; verify its `NEXT` install path has no other entry before deleting).
6. `native/crates/core/src/config.rs:283-310` `Value::wire`/`from_wire`: "a (kind, text) pair for a caller outside Rust" (the settings facade, TMP-33). `from_wire` is used only by `config/tests.rs:1849-1854`; `wire().1` has one user (`app/src/logs.rs:173`), which only wants the text.
7. `native/crates/core/src/pairing.rs:209-212` `upper_id` "for the facade" (TMP-50 facades removed): no user at all.
8. `native/crates/core/src/device_aliases.rs:139` `stored_key_of` (no user) and :611 `drop_cache` (tests only; the TMP-51 `_drop_cache` seam).
9. `native/crates/core/src/notices.rs:214-218` `Topic::sole_sender`: "named by the Python module until its Rust owner lands"; no user.
10. `native/crates/core/src/module_file_io.rs:444-445` `Newline::from_python` ("Python's argument"): tests only.
11. `native/crates/core/src/config.rs:810-856` `take_damaged_copy`, `current_view`, `entry_raw`, `put_raw`, `save_now_to` ("Python `save_now(path)`"): no user anywhere (facade API).
12. `native/crates/core/src/history/files.rs:49` `with_identity`, `native/crates/core/src/history_modules.rs:342` `before_change_with`, :354 `knows_pictures` (`str(path) in _last_pictures`): no user anywhere (TMP-48 facade API).
13. `native/crates/os_win/src/diagnostics.rs:304,308,341` `VersionFacts.frozen` (always `true`, `app/src/diag_source.rs:188`) and `pyside` (always `None`, :191). The saved file keeps `"frozen": true`, so see B7.
14. `native/crates/ui/src/osc_card_model.rs:97-119,158,246` `IN_PYTHON` / `InPython`: still a working re-entrancy guard, but named and documented as "a call into Python". Rename, don't remove.
15. `native/crates/ui/src/scripts_model.rs:1109-1110` `_backend_type`: a dummy fn under `#[allow(dead_code)]` "for the generated code"; remove (use the import directly).
16. `native/Cargo.toml:41-43` the C zlib backend (libz-sys, a C build dependency) chosen "so deflate output equals Python's zlib byte for byte". `native/crates/core/src/stores.rs:1591` already says the bytes differ from Python's. Check whether any saved `.gmap`/History answer needs byte equality; if not, the pure-Rust `miniz_oxide` backend removes the C build.

Larger, keep for now but plan: `native/crates/ui/src/action_editor_host.rs:1-110` and `action_editor_models/simple_support.rs:245-330`. The editors still call their data through a string-named `EditorBackend::call(handle, "name", Vec<Value>)` with a `PyError { class: "AttributeError", ... }`. That was the hybrid's Python bridge (TMP-4, TMP-9 removed); `RustEditorBackend` is now the only implementation. The functions `py_val`, `py_setter`, `py_variant`, `py_setter_then`, `py_object` are this bridge's Rust half. Making these direct typed calls is a real refactor (no timing data; rough guess several agent-hours), not a quick tidy-up. At least reword the docs (see D).

## B. Python-shaped but user-visible (keep unless the user wants to change it)

1. `native/crates/core/src/os_errors.rs` (2,242 lines): Python's `OSError` texts for every Windows error code (`[WinError 5] Access is denied: '...'`). These appear in messages the user reads.
2. `native/crates/core/src/pyjson.rs` (918 lines): the JSON error texts shown for a damaged file (CPython scanner port, `module_file_io.rs:12` "the reasons shown to the user carry Python's own words"). It also holds the `"\0py-int:"`/`"\0py-float:"`/`"\0py-surrogate:"` held values (18 users) for files "Python wrote". Unreleased program with no Python-written files: a candidate to simplify, but it changes file reading, so it needs the user's call.
3. `native/crates/core/src/profile_xml.rs:241,252` `py_bool`/`py_float`: `True`/`False` and Python float text in profile XML. This is the file format.
4. `native/crates/core/src/config.rs:262-280,1066` `python_type_text` puts `<class 'pathlib._local.WindowsPath'>` and similar text into a settings error message.
5. `native/crates/ctl/tests/help_vs_python.rs`, `format_vs_python.rs`, `json_errors_vs_python.rs`: gremlin-ctl's help and usage errors are argparse-shaped. `native/crates/app/src/shell/start_steps.rs:219-225` falls back to the program name `joystick_gremlin.py` in the usage text; reword that fallback to `gremlin_platforms.exe` (unreleased: this is a small spec-free tidy-up).
6. `native/crates/core/src/notices.rs:8` `Topic::python_name` (34 uses): the control API's event names and QML's `signal.<name>`. The names stay; rename the method to `name`.
7. Save Diagnostics' versions entry (`native/crates/os_win/src/diagnostics.rs:334-345`): keys in Python's order, `"frozen": true`, `"python"` (now the embedded Python's version, which is valid). Drop `frozen` if the user agrees.
8. About 10 Python-exception-shaped error types whose class names (`ValueError`, `KeyError`, `AttributeError`, `RuntimeError`, ...: 407 literals) reach log lines and control API errors: `ui/src/action_editor_host.rs:34`, `ui/src/main_window.rs:47`, `ui/src/scripts_window.rs:34`, `ui/src/sensitivity_window.rs:37`, `ui/src/device_map/chips.rs:24`, `os_win/src/diagnostics.rs:353`, `app/src/profile_host.rs:151`, `helper/src/drivers.rs:656`, `core/src/dest_text.rs:24`, `core/src/script_list/variable.rs:24`. TMP-23 kept class-name prefixes on purpose. Unifying them into one Rust error type is in C.
9. `native/crates/os_win/src/instance_win.rs:9-16,175` the lock file uses Qt `QLockFile`'s content so that "a copy built with Qt's own QLockFile reads our lock": only the PySide copy did. The format is harmless; reword the doc.
10. Text rules: search's casefold/upper tables (`core/src/pytext.rs`, `pytext/*.txt`), `core/src/search_query/pyre.rs` (Python `re` case rules), `ui/src/notes.rs` + `notes_testdata/entities_table.rs` (html.unescape), `core/src/pytime.rs`. These decide what search matches and how notes show. Keep; the docs should say the tables are kept by hand (their generators are gone).

## C. The Python-emulation layer and duplicated helpers

The core owners already exist: `core/src/py_repr.rs` (269 lines, 106 user files), `pyfloat.rs` (242, 57), `pyjson.rs` (918, 92), `pytext.rs` (403, 126), `pytime.rs` (325), `os_errors.rs` (2,242). Every crate depends on `gremlin_core`, but many private copies remain. Recommendation: one owner per rule in core, named after what it does (e.g. `text::strip`, `json_value::display`, `number::format_g`), not after Python. Effort: no timing data; rough guess 1-2 agent-hours per family, done in groups.

| Family | Copies (file:line) |
|---|---|
| `py_str` (JSON value as text) | actions/src/send_osc.rs:34, actions/src/gmap_write/send_osc.rs:61, app/src/osc_feedback.rs:118, core/src/control.rs:997, core/src/device_pack/values.rs:24, core/src/history.rs:284, core/src/osc.rs:452, core/src/wire.rs:308, ctl/src/client.rs:172, ui/src/driver_input_window.rs:894, ui/src/hidhide_window.rs:982, ui/src/search_window.rs:166, ui/src/py_value.rs:126, ui/src/backends/osc_py.rs:25 (4 others already delegate to `py_repr::value_str`) |
| `py_int` | core/src/device_pack/values.rs:44, core/src/library.rs:3368, core/src/modules.rs:113, core/src/module_import.rs:87, core/src/osc_rows.rs:458, core/src/search_query.rs:119, core/src/updater.rs:129, os_win/src/http.rs:606, ui/src/action_editors/condition.rs:381, ui/src/backends/hidhide.rs:160, ui/src/binding_pages/control_layout.rs:107, ui/src/device_library_window.rs:117, ui/src/screen_saver_window.rs:271, ui/src/main_window/device.rs:90 |
| `py_bool` ("True"/"False") | actions/src/macro_action.rs:1190, app/src/binding_builder.rs:196, core/src/profile_xml.rs:241, drivers/src/hidhide_setup.rs:796, ui/src/hidhide_window.rs:179, ui/src/main_window/backend.rs:264 |
| `py_eq` (1 == 1.0 == true) | core/src/history_modules.rs:158, core/src/osc_files.rs:172, core/src/osc_rows.rs:360, ui/src/action_editor_backend/macro_tag.rs:220, ui/src/osc_feedback_window.rs:172 |
| `py_truthy` | core/src/modules.rs:128, ui/src/backends/hardware_layout.rs:244, ui/src/main_window.rs:241, ui/src/screen_saver_window.rs:246 (differs: `is_none_or`), input_tester/src/pytext.rs:45 |
| `py_strip`/`py_space` (core has `pytext::strip`/`is_space`) | core/src/device_zip/template.rs:173, core/src/history_profile.rs:205, os_win/src/power_requests.rs:159-165, ui/src/notes.rs:76-83, ui/src/screen_saver_window.rs:242, ui/src/search_window.rs:149 |
| `splitlines` | app/src/shell/dialogs.rs:141, core/src/osc_device_model.rs:386, input_tester/src/pytext.rs:10, os_win/src/power_requests.rs:169, ui/src/live_log_window.rs:91 |
| `format(x, "g")` | core/src/control.rs:1017, core/src/osc_device_model.rs:800, core/src/screen_saver.rs:822, os_win/src/hid_report_scan.rs:271, ui/src/screen_saver_window.rs:383, ui/src/trace_window.rs:221 |
| float repr | core/src/py_repr.rs:48 (owner), core/src/fingerprint.rs:450, os_win/src/osc_net.rs:352, core/src/profile_xml.rs:252 |
| str repr | core/src/py_repr.rs:11 (owner), os_win/src/hid_report_scan.rs:129 `py_repr_str` |
| `normpath` | app/src/shell/start_steps.rs:260, core/src/config.rs:1694, os_win/src/process_paths.rs:117, ui/src/folder_memory.rs:39 |
| `natural_key` | core/src/pytext.rs:194, ui/src/binding_pages/keyboard_layout.rs:70 (its own parity test exists only because it is a copy) |
| JSON dumps | core/src/pyjson.rs:822 (owner), core/src/control.rs:1051, core/src/fingerprint.rs:375, core/src/device_zip.rs:243-248, core/src/config.rs:1745, ui/src/device_map/delete.rs:155, ui/src/device_map/hardware.rs:373-377, ui/src/device_pack_window.rs:292, ui/src/window_placement.rs:171-176 |
| `py_float` of a value/text | core/src/history.rs:360, core/src/module_pictures/device_image.rs:119, ui/src/backends/hidhide.rs:155, ui/src/osc_feedback_window.rs:99, ui/src/screen_saver_window.rs:284, ui/src/window_plumbing/windows.rs:384 |
| Python error types | the 10 types in B8 |
| `PyInt` | core/src/pyfloat.rs:38 and ui/src/py_value.rs:17 (two different `PyInt`s) |
| `Clipboard` | traits ui/src/backends.rs:103 and ui/src/backends/osc_server.rs:61 (different signatures); adapters app/src/layout_pages/install.rs:204, app/src/screen_ports.rs:105, app/src/search_health.rs:531 |

### HELPERS result (2026-12-21, branch cu-helpers)

Done: see program map page 14, entry "HELPERS". Copies kept, and why (each differs from the core owner; a difference marked *bug* is Python-unlike and was reported, not changed):

- `truthy` (JSON): copies in excluded files left for their owners: `core/config.rs`, `core/device_aliases.rs`, `core/history_modules.rs`, `core/screen_saver/disabler.rs`, `ui/action_editors/base.rs`, `ui/action_editor_backend/macro_tag.rs` (all identical to `json_value::truthy`, safe to switch). Not the same rule (other value types): `actions` `InputValue` truthiness (`macro_action.rs` copies `props::truthy` exactly; `tempo.rs` treats a centred hat as false), `core/osc.rs` (OSC values), `ui/osc_server_model.rs` (QVariant), `ui/backends/update.rs` (setting values), `ui/action_editors/macro.rs`.
- `py_str`: `actions/send_osc.rs` (None prints as "", floats in Rust's Debug form), `app/osc_feedback.rs`, `core/control.rs`, `core/device_pack/values.rs`, `core/wire.rs`, `ctl/client.rs`, `ui/driver_input_window.rs`, `ui/search_window.rs`, `ui/py_value.rs`: lists and dicts print as JSON and floats as serde does (`1e16`, `1e-5`), not Python's repr (*bug* only where such values reach them). `core/osc.rs` and `ui/backends/osc_py.rs`: OSC values, and the two differ from each other on a time tag. `ui/hidhide_window.rs`: its own row value type.
- `py_eq`: `core/osc_files.rs` (held NaN/Infinity texts, exact big ints), `core/history_modules.rs` (excluded; exact big ints), `ui/action_editor_backend/macro_tag.rs` (excluded; no list/dict recursion, so `[1] != [1.0]`: *bug*).
- `py_int`: `core/library.rs`, `core/modules/claims.rs`, `core/device_pack/values.rs` read text with Rust's `trim().parse()` (no `_`, no other scripts' digits; *bug*); claims and device_pack also refuse floats from 9e18. `core/osc_rows.rs` returns Python's error texts; `core/search_query.rs`, `ui/device_library_window.rs`, `os_win/http.rs`, `ui/binding_pages/control_layout/rows.rs`, `input_tester/pytext.rs::to_int` are ASCII-only or refuse on overflow (*bug*, minor); `core/updater.rs` i128; `ui/py_value.rs` (its own `PyInt` with Python's 4300-digit limit); `ui/action_editors/condition.rs` (excluded); `ui/main_window/device.rs` (input ids, not JSON).
- `py_float`: `ui/backends/hidhide.rs`, `ui/window_plumbing/windows.rs`, `core/module_pictures/device_image.rs` read text their own way (Rust trim, missing forms; *bug*, minor); `ui/screen_saver_window/parse.rs` `py_float` is `float(value or 0.0)` with 0.0 on failure (a different rule); `core/history/helpers.rs` is the only copy of its rule.
- `format(x, "g")`: `ui/trace_window.rs`, `os_win/osc_net.rs` give "0" for -0.0 where Python gives "-0" (*bug*; switching to `py_repr::format_g` fixes it); `app/osc_host/rows.rs` picks the form before rounding (999999.5 gives "1000000", Python "1e+06"; *bug*); `core/screen_saver.rs` `fmt_g` is a plain number text, not `g`.
- float repr: `os_win/osc_net.rs` `py_float` (Rust Display for tiny/huge floats: *bug*); `core/fingerprint.rs` `python_float_repr` is the JSON form (`NaN`, `Infinity`). `stores::python_float_text` and `profile_xml::py_float` equal `py_repr::float_repr` (handed to another agent with `py_bool`).
- str repr: `os_win/hid_report_scan.rs` `py_repr_str` escapes only ASCII controls (Python also escapes other unprintables; *bug*, minor).
- `normpath`: `ui/folder_memory.rs` (simplified UNC and drive split), `app/shell/start_steps.rs` (on `Path` components), `core/config.rs` (excluded) differ from `os_win/process_paths::nt_normpath` (Python 3.13's `ntpath.normpath`) on unusual roots.
- JSON dumps: the ui `dumps`/`dumps_default`/`dumps_indent1` and `device_zip::dumps_indent*` already call `pyjson::dumps`. `core/control.rs` `py_dumps` (serde number and string forms), `core/fingerprint.rs` `python_json_dumps_sorted` (no held-literal handling) and `core/config.rs` (excluded) differ.
- Python error types: none identical (`scripts_window::PyError{kind,msg}` and `script_list::PyFail{class,text}` have the same shape but other names and methods; the two `PyOsError`s differ in `class` type).
- `PyInt`: two different types (core: any size; ui: small/wide with the 4300-digit limit). `Clipboard`: the two traits differ (`()` vs `bool`); the app's adapters differ (Search/Health logs a debug line when there is no clipboard).

## D. Comments and docs that point at retired Python

None of the generator scripts exist any more (no `gen_*.py`/`make_*.py` in the repo; `native/` has no testdata README). Counts by crate (lines naming a `.py` file):
actions 252, app 140, core 489, ctl 6, drivers 22, helper 10, input_tester 12, os_win 77, plugin_elite 25, ui 789, ui_shim 15 (scripting 80, legitimate).

1. **Wrong statements: the hybrid described as current (reword, 205 production lines: ui 164, core 16, app 10, os_win 9, actions 3, drivers 2, ui_shim 1).** These mislead a reader. Examples:
   - `ui/src/action_editor_host.rs:7` "The action's data stays in Python"; :54 "The Python side of the editors (`gremlin/ui/rust_action_editors.py`)".
   - `ui/src/action_editor_models/macro_editor.rs:10` "The macro's data stays in Python"; `simple_support.rs:245-321` "the editor's Python data side".
   - `ui/src/lib.rs:11-24` the QML module naming plan: "Python's URIs ... stay Python's while both run", "decided when PySide6 leaves (stage I/J)".
   - `actions/src/action_feedback/parity_tests.rs:3` "the editor is still Python".
   - `app/src/library_store.rs:15`, `app/src/viewer_owners.rs:22,55` "no Rust owner yet".
   - `app/src/output_devices.rs:5` "the real drivers come with TMP-82" (TMP-82 is removed).
   - `app/src/shell/program.rs:331` "normal mode's real drivers are not built yet".
   - `app/Cargo.toml:16` "J3 turns it on"; `ui/src/backends/{hardware_host.rs:467, modules.rs:14, live_log.rs:17}`, `ui/src/action_editor_backend/rest_world.rs:5`, `ui/src/qt_picture_probe.rs:10`, `app/src/viewer_owners.rs:834` "the app ... at J3".
   - C++ headers: 24 headers and 21 `.cpp` files under `ui/` say "for Python's signals" / "as PySide did" (e.g. `ui/include/gremlin_ui_device_map.h:50,73`, `gremlin_ui_axis_series.h:15`, `gremlin_ui_logical_selector.h:12`).
2. **Instructions that can no longer be followed (reword to "saved answers, kept by hand"; 211 lines: ui 106, core 59, os_win 13, app 12, actions 6, drivers 4, ui_shim 3, helper 2, ctl 1, scripting 1).** For example "`testdata/expected.json` was written by `test/golden_files/make_action_tree_expected.py`" (`core/src/action_tree/tests.rs:3`), `ui/src/notes_testdata/entities_table.rs:1` "Generated by gen_unescape.py", `core/src/pytext.rs:9`, `core/src/wire.rs:3-6` (twin of `gremlin/pipe_wire.py`, "held to ... byte for byte"), `ui_shim/include/gremlin_pictures_shim.h:2-4` "see src/pictures_ffi.rs for the Python each function matches", `ui/src/action_editor_models/macro_editor/tests.rs:3` (points at `test/unit/test_macro_rust.py`, which is deleted). Two testdata files carry `"about"` text, one naming Python (`app/src/history_host/testdata/expected.json:2`).
3. **History (harmless; reword only when the file is touched):** about 160 "Rust twin of / port of / mirrors Python `x`" lines (e.g. `core/src/control.rs:5`, `core/src/updater.rs:5`, `app/src/runtime/devices.rs:3`), the `lib.rs` module comments `core/src/lib.rs:8-112` "(gremlin/x.py)", and the "Differences from Python" sections (about 25 modules, e.g. `core/src/history.rs:25`, `os_win/src/diagnostics.rs:12`). These record where the rule came from. They are not wrong, but they no longer help a reader. Suggestion: keep spec refs (`04 S14`), drop the `.py` names over time.

## E. Dead code, allows, TMP

- **Zero-use pub functions** (no reference anywhere in `native/` or QML apart from the definition; rustc does not warn on `pub`): `core/src/clock.rs:384` `is_sleeping`, `core/src/history.rs:1581` `make_entry`, `core/src/usages.rs:47` `role_title`, `core/src/wiring.rs:2740` `modes_mut`, `ctl/src/cli.rs:1106` `default_timeout_text`, `os_win/src/sendinput.rs:194` `virtual_code_for`, `plugin_elite/src/vjoy_order.rs:61` `is_confirmed`, `ui/src/device_map/photo_url.rs:209` `clean_url`, `ui/src/main_window/device.rs:785` `type_name_of`, `ui/src/window_trace_model.rs:742` `window_trace_poke` (doc says "Tests:" but no test calls it), plus A6-A12. Remove.
- **Tests-only pub functions** (147 heuristic candidates in all; the list is in this sweep's scratch output). Most are test seams and acceptable, e.g. `core/src/trace_response.rs:1030-1050` (5 `response_*`), `ui/src/system_tray.rs:905-971` (8 `system_tray_*`), `ui/src/window_trace_model.rs:339-752`. Recommendation: mark them `#[cfg(test)]` or `pub(crate)` so dead ones show up as warnings. A tool pass (`cargo +nightly rustc -- -W unreachable-pub` or `cargo-udeps`/`warnalyzer`) would settle the rest. Effort: no timing data; rough guess 30-60 min.
- **Stale `#[allow(dead_code)]`** (13): `ui/src/action_editor_models/simple_support.rs:161,182,193,199,209,230,248,257,270,280,310,324,387`. Every item has callers in `simple_editors.rs` (include!d in the same module). Remove the attributes.
- `ui/src/scripts_model.rs:1110` (A15).
- **`allow(dead_code)` reasons that name the hybrid's stages** (15, of 142 `cfg_attr(not(feature = "qt"), allow(dead_code))` in `app`, which are correct: CI's `cargo test --workspace` builds `app` without Qt): `app/src/main.rs:53,86,157,200` "built by the runtime at the switch (J3)", `app/src/test_mode.rs:1434,1462,1474,1486,1612`, `app/src/library_host.rs:248`, `app/src/osc_host.rs:644,651`, `app/src/tray_host.rs:105`, `app/src/viewer_owners.rs:133`. Reword to "(feature qt)".
- **Cargo features**: `qt` (app), `qt_base` (ui), `qt` (ui_shim, input_tester), `test-rules` (core): all are enabled by CI or dev-dependencies. None is dead.
- **TEMP (TMP-n) comments**: none in `native/` (0). Plain TMP refs in docs: TMP-83 (`app/src/main_health.rs:3`, `main_run.rs:3`, `mapper_wiring.rs:3`, `profile_port.rs:8`, `actions/tests/auto_mapping_golden.rs:280`, `app/src/mapper_wiring/tests.rs:191`), TMP-319 (`app/src/modules_world/store_calls.rs:3`, `modules_world/tests.rs:3`, `program_screens.rs:176`, `main_health.rs:3`), TMP-82 (`app/src/output_devices.rs:5`). All three are `removed` in `claude/plans/rust-port-temporary-code.md`. The refs are history; only `output_devices.rs:5` is wrong (it says the work is still to come).
- No `.rs` file in `native/` is left out of the build; this sweep did not find any orphan file. Not proven: `include!` and `#[path]` were checked by reading, not by a build.

## F. Tests that only checked Python parity

- No test was found that compares against a Python behaviour list with no Rust meaning, apart from the in-flight validity/registry pair. The 17 `*/parity_tests.rs` files (actions 2, app 2, core 8, os_win 1, ui 4) and the 3 `ctl/tests/*_vs_python.rs` files still assert real Rust behaviour against saved answers. Keep them; reword the headers ("Parity with Python `x`" becomes "Expected results (saved answers) for ...") and drop "Known difference" notes that compare with Python (`core/src/updater/parity_tests.rs:4`, `core/src/error/parity_tests.rs:5`).
- Tests of code in A (remove with that code): `core/src/screen_saver/disabler/tests.rs:541` (`..._from_source_runs_the_script`), :627 (`..._launched_venv_python_has_no_pid_to_check`, plus the `connects_itself` asserts at :628-637); `input_tester/src/state/tests.rs:647` (restart_args with python.exe); `core/src/config/tests.rs:1849-1854` (`from_wire`); `ui/src/binding_pages/keyboard_layout/parity_tests.rs` (tests the duplicate `natural_key`; goes when the copy goes).
- `actions/tests/auto_mapping_golden.rs:30,318` `PYTHON_NOT_SAVED_NOTE`: strips a Python-only note from the saved answer before comparing. Fine as it stands; the constant name could say "saved answer's note".
- Naming: 815 test function names contain "python" (e.g. `the_qt_cases_match_python`, `ui/src/backends/hardware_host/tests.rs:500`). Leave them, or rename when a file is touched. Low value.

## G. Other maintainability

Functions over 300 lines (brace count): `ctl/src/cli.rs:538` `batch_request` (590), `app/src/shell/program.rs:536` `install_screens` (481), `core/src/device_pack/merge.rs:24` `merge_module` (372) and `core/src/device_pack/apply.rs:144` `apply_zip_steps` (366) (device_pack: check against the in-flight split), `os_win/src/speech/edge/protocol.rs:401` `config_frame` (365, mostly data), `plugin_elite/src/moves.rs:347` `move_plan` (314), `app/src/shell/program.rs:1242` `build_app` (301); test `core/src/config/tests.rs:1341` `wrong_type_text_is_pythons` (492).
Largest files: `app/src/test_mode.rs` 7,257 lines, `core/src/library_copy.rs` 4,512, `ui/src/action_editor_models.rs` 4,143 (plus 8 `include!`d parts).

## Top 10 findings

1. About 100 private copies of the same Python-text helpers in 17 families (C), including 14 `py_str`, 14 `py_int` and 6 `format_g`, even though `gremlin_core` already has owners for most of them.
2. The old program's detection is still in the instance check: `joystick_gremlin.exe` plus a 4 s PowerShell scan for `python.exe joystick_gremlin.py` (A1-2; check the spec).
3. About 12 makers "for Python" with C++ entry points and no caller (A5), which the hybrid's PyO3 extension used.
4. The Screen Saver helper's "Python from source" launch variant and `connects_itself` are dead (A3).
5. The Input Tester's `from_source`/`SOURCE_NOTE` path is dead, since the value is always false (A4).
6. Settings, History and pairing facade API with no users: `from_wire`, `take_damaged_copy`, `entry_raw`, `put_raw`, `save_now_to`, `current_view`, `with_identity`, `before_change_with`, `knows_pictures`, `upper_id`, `stored_key_of`, `sole_sender` (A6-A12).
7. 205 production comments still describe the hybrid as current ("the action's data stays in Python", `ui/src/lib.rs` naming plan) (D1).
8. 211 "made by `make_*.py`/`gen_*.py`" lines point at generators that no longer exist (D2).
9. 13 stale `#[allow(dead_code)]` in `simple_support.rs`, and 15 allow reasons naming "J3 / the switch" (E).
10. The action editors still talk to their data through the hybrid's string-dispatch `EditorBackend` + `PyError` bridge. This is a larger refactor, so plan it rather than do it now (A, end).
