# Golden files

Saved files written by today's Python program, kept so the Rust port can be
proved to read and write the same MEANING (user decision 3a in
`claude/plans/rust-port.md`: same meaning of saved files and the exact
fingerprint recipes; the layout may differ).

**Since 2026-12-21 (user decision, D-RUST-J-PY-SOURCES) these files are kept by hand.** The Python program is
no longer maintained, so the generators (`make_*.py`, `golden_boot.py`, `compare.py` and the sample makers) and the
frozen Python they ran are deleted. Each saved file below is the expected result of the Rust tests that read it;
change one only when the Rust program's behaviour changes on purpose (spec change), and edit the file itself. The
"Made by" column and the "Regenerate" section name the retired generators and are history only. The one exception
is `pipe_wire_handshake.json`, which `python test/unit/test_pipe_wire.py --update` still writes (that test checks
the control API client's own `tools/gremlin_mcp/pipe_wire.py`).

| Folder | Holds | Made by (generator retired 2026-12-21: kept by hand) | Tested by |
|---|---|---|---|
| `profile/` | profile XML files | `profile/make_samples.py` | `test/unit/test_golden_profile.py` |
| `profile_sections/` | profile with unknown top-level sections (Python drops them on save; not round-trip, so apart from `profile/`) | `profile_sections/make_sections.py` | Rust `profile_model::tests::unknown_sections_are_dropped_on_save_byte_for_byte_as_python_does` |
| `stores/` | store files (JSON, XML) | see its own notes | `test/unit/test_golden_stores.py` |
| `script_api.json` | the interface user scripts use: `gremlin.user_script` and the modules scripts import (names, signatures, defaults, class members); the Rust-hosted `gremlin` package must offer it | `python test/unit/test_golden_script_api.py --update` (temporary USERPROFILE) | `test/unit/test_golden_script_api.py` |
| `driver_abi.json` | the driver binary interface as the Python code declares it: dill, vJoy, ViGEm and SendInput structures (size, alignment, field offsets), DLL functions and callbacks (64-bit); the Rust declarations must match | `python test/golden_files/make_driver_abi.py` | `test/unit/test_golden_driver_abi.py` |
| `pipe_wire_handshake.json` | gremlin-pipe 1 handshake vectors: for a fixed key and fixed nonces, the HMAC input texts, the client and server MACs (links `control` and `helper`) and the exact encoded bytes of every handshake frame; the Rust pipe module must produce the same bytes | `python test/unit/test_pipe_wire.py --update` | `test/unit/test_pipe_wire.py` |
| `axis_math.json` | the pure axis math: deadzone, Piecewise Linear and Cubic Spline curves, Response Curve (deadzone then curve), Axis Sensitivity (and its clamps), Dual Axis Deadzone, Merge Axis operations, Split Axis; inputs and the Python results (Dual Axis Deadzone's math is copied from its functor) | `python test/golden_files/make_axis_math.py` (temporary USERPROFILE) | `native/crates/actions/src/math.rs` tests (1e-12) |
| `osc_rows_expected.json` | OSC's editable rows as the Python program edits them (`make_osc_rows_expected.py <repo> <out>`, run with a temporary USERPROFILE and the built `gremlin_ui.pyd`): `rows` (OscRows create / update / set_label / delete / set_layout / load_dict sequences with every error text), `settings` (the page model's pure functions over corpora), `model` (add, import, update_settings, the three slots with their notices, edit note, Setup trace lines and logs; Companion text), `files` (load / save / save_if_dirty / reload over OSC's module file). Replayed by `core::osc_rows`, `osc_device_model` and `osc_device` tests. |
| `osc_vectors.json` | OSC as today's Python handles it: message and bundle datagrams (hex) with the values python-osc reads from them, bundle flattening and time order for a fixed clock, bad datagrams, bundle encoding, address patterns (`gremlin.osc_pattern`: matches, bad-pattern reasons, `check`), and the value helpers (`is_pressed`, `guess_input_type`, `_number`); the Rust OSC module must match byte for byte | `python test/golden_files/make_osc_vectors.py` (temporary USERPROFILE) | `native/crates/core/src/osc.rs` tests |
| `helper_vectors.json` | what Gremlin Device Helper answers as the Python helper does: device id checks and `check_request`, one request answered with a scripted pnputil, and driver jobs run with a scripted command runner (the commands issued and the result), plus the parsers and signer texts; the Rust helper must match | `python test/golden_files/make_helper_vectors.py` (temporary USERPROFILE; it never runs a real command) | `native/crates/helper/tests/vectors.rs` |
| `control_answers.json` | the control API's call layer: the declared test calls (as `help` lists them), requests (also as bytes, oversize, not JSON, switch off) and the exact answers and `API:` log lines of `control_api.handle_request` / `handle_bytes` | `python test/golden_files/make_control_answers.py` (temporary USERPROFILE) | `native/crates/core/src/control.rs` tests (numbers compared by value) |
| `key_tables.json` | the keyboard key tables and lookups of `gremlin/keyboard.py` (73 keys, `modifier_keys`, 122 ordered lookup steps over a fixed US-style layout) | `python test/golden_files/make_key_tables.py` (temporary USERPROFILE) | `native/crates/core/src/keys.rs` tests |
| `script_host_parts.json` | what Python answers for parts of the script API the Rust script host builds: the `MouseButton` and `AxisMode` lookups and error texts, `MouseButtonAction`'s check, `OscRow`'s derived fields, `JoystickDecorator`'s fields for good and bad guids | `python test/golden_files/make_script_host_parts.py` (temporary USERPROFILE; builds plain objects, hooks off) | `native/crates/scripting/tests/host_golden.rs` |
| `native/crates/core/src/library_copy/testdata/` (not in this folder) | the profile and module bytes Python writes for Change vJoy Output and Swap (`co1`, `co2`, `swap` files, with their inputs; inputs saved once by Python first) | `python test/golden_files/make_library_copy_expected.py <repo root> <output folder>` (temporary USERPROFILE) | `native/crates/core/src/library_copy.rs` and `library_swap.rs` tests |
| `native/crates/core/src/device_pack/testdata/` (not in this folder) | the pack zips, inputs and expected results Python gives for Device Pack import (`imp1` to `imp3`: the JSON, the input and profile XML, and the pack `.gmap`; W-MAP30 adds `new1`, `new2` (a pack imported as a new device), `und1`, `und2` (Undo Import, each with its undone profile) and `xml_errors.json` (the expat texts)) | `python test/golden_files/make_pack_import_expected.py <repo root> <output folder>` (temporary USERPROFILE) | `native/crates/core/src/device_pack/tests/` (`golden.rs`, `new_device.rs`, `undo.rs`) |
| `native/crates/core/src/device_zip/testdata/` (not in this folder) | the `.gmap` inputs and the zip entries Python writes for each case (`plain.json`, `profile.xml`, `meta.json`, `inputs_left`, `inputs_vjoy1`, damaged and missing-file cases): entry order and text; W-MAP30 adds `profile_norm.xml`, `wires_norm.json` and `read_back_bad.json` (the action write and the read-back checks) | `python test/golden_files/make_gmap_expected.py <repo root> <out dir>` | `native/crates/core/src/device_zip/tests.rs` |
| `native/crates/core/src/library_profiles/testdata/` (not in this folder) | the inputs and expected results Python gives for the profiles that aren't open (`lp1.json`, `lp1_in.xml`, `lp1_profile.xml`) | `python test/golden_files/make_library_profiles_expected.py <repo root> <out dir>` | `native/crates/core/src/library_profiles.rs` tests |
| `ssm_scan.json` | what Screen Saver Mode's Refresh Devices and Refresh Programs / Ignore give without hardware: `power_requests` parsing, merge, split, name checks, ntpath basename, elevated command line, `list_requests` / `set_ignored` with a scripted runner (results, trace lines, log lines), and `hid_report_scan.scan` with a scripted device set and clock (rates, call order, trace) | `python test/golden_files/make_ssm_scan_expected.py` (temporary USERPROFILE; nothing elevates or opens a device) | `native/crates/os_win/src/power_requests/tests.rs`, `native/crates/os_win/src/hid_report_scan/tests.rs` |
| `process_paths_expected.json` | the running-program path checks of `gremlin/process_paths.py`: the path keys (`_key`, `_name`) over 40 paths, `game_path_problems`, `old_tester_entry` / `tester_path_problem`, `started_before`, `stale_text`, and `_filetime` in a fixed zone (TZ=XYZ-5) | `python test/golden_files/make_process_paths_expected.py <repo root> test/golden_files/process_paths_expected.json` (temporary USERPROFILE; no real process is read) | `native/crates/os_win/src/process_paths/tests.rs` |
| `input_tester_link_expected.json` | `gremlin/input_tester_link.py` over a temporary folder with its process start, window raise, watch timer, device-change signal, trace line and every source of facts replaced by recorders (made by `make_input_tester_link_expected.py`): 14 scenarios of steps with each answer, the tester folder's files, the exact `expected.json` text, starts, raises, hook calls, trace lines, signal hooks, timers and log lines, plus `_app_is`, `expect_hidden` and `result_text` tables; checked by `os_win::input_tester_link::tests` |
| `startup_entry_expected.json` | `gremlin/startup_entry.py` over a fake Run key and StartupApproved record: `command`, `state` / `is_enabled` (27 cases), `set_enabled` (store calls and `system` log lines, with a store that works and one that raises OSError 5) | `python test/golden_files/make_startup_entry_expected.py <repo root> test/golden_files/startup_entry_expected.json` (temporary USERPROFILE; the real registry is never touched) | `native/crates/os_win/src/startup_entry/tests.rs` |
| `device_reset_expected.json` | `gremlin/device_reset.py` and `device_reset_log.py` over fakes: `list_devices` (6 cases), `reset` (16 scripted presence / runner / clock scenarios), `ResetResult.text`, `_batch_text`, `_parse_results`, `_run_batch` with a fake launcher, `running_listed_games`, the results log (`outcome_text`, `report`, `report_back`), and `_rows_from_groups` over a fake device tree | `python test/golden_files/make_device_reset_expected.py <repo root> test/golden_files/device_reset_expected.json` (temporary USERPROFILE; nothing is listed, reset or elevated) | `native/crates/os_win/src/device_reset/tests.rs`, `native/crates/drivers/src/hidhide_setup/tests.rs` (`reset_rows`) |
| `diagnostics_expected.json` | `gremlin/diagnostics.py`: `user_names`, `scrub` (154 cases), `scrub_name` (90), `default_name` and the made stamp (TZ=XYZ-5), `versions`, `devices`, `collect` over faked program state, the zip's entries for seven plans over a folder of fixed files with a 2 KB log limit, `save`, `failure_text`; with `native/crates/os_win/src/diagnostics/casefix.txt` (the extra case equivalences Python's `re` applies with IGNORECASE) | `python test/golden_files/make_diagnostics_expected.py <repo root> test/golden_files/diagnostics_expected.json` (temporary USERPROFILE; writes only its own temporary folder) | `native/crates/os_win/src/diagnostics/tests.rs` |
| `hidhide_setup_expected.json` | `gremlin/hidhide_setup.py` over a dict-backed Configuration, a fake driver and a fake Input Tester link: the 12 options, the readers and writers of the saved setup, `forget_devices`, `forget_unlisted_photos`, `apply_on_start` and `apply_saved_list` (19 scripted cases each: driver calls, stored settings, log lines, link calls), and `QUrl.toLocalFile` / `Path.as_uri` over fixed URLs and paths | `python test/golden_files/make_hidhide_setup_expected.py <repo root> test/golden_files/hidhide_setup_expected.json` (temporary USERPROFILE; no driver is touched) | `native/crates/drivers/src/hidhide_setup/tests.rs` |
| `history_describe.json` | what Tools › History shows for varied entries as `history_restore.describe` makes it (texts only) plus `restore_title` / `original_title` / `_when` / `_time` / `_day` / `_tags`; other subsystems' text recorded and replayed by the Rust fake host; local offsets recorded | `python test/golden_files/make_history_describe.py` (temporary USERPROFILE) | `native/crates/core/tests/history_golden.rs` |
| `native/crates/core/src/pytext/python_alnum.txt`, `python_casefold.txt`, `python_lower.txt`, `python_unprintable.txt` (not in this folder) | Python 3.13's text rules as tables: the characters `str.isalnum` accepts (ranges), the `str.lower` and `str.casefold` maps, and the characters `str.isprintable` rejects (ranges), all as hex | `python test/golden_files/make_pytext_tables.py` (see the script's header; written into the Rust folder) | `native/crates/core/src/pytext.rs` (6 tests) and `native/crates/input_tester/src/pytext.rs` (4) |
| `native/crates/core/src/fingerprint/windows_lower.txt` (not in this folder) | the lower-casing table of Windows path folding (`ntpath.normcase`), one character per line, as hex | `python test/golden_files/make_fingerprint_tables.py` (see the script's header) | `native/crates/core/src/fingerprint.rs` (16 tests with the other fingerprint checks) |
| `native/crates/core/src/health/testdata/expected.json` (not in this folder) | Health's rows, findings and broken count for each case of the script: the profiles `actions_all.xml` and `macro_osc.xml` | `python test/golden_files/make_health_expected.py <repo root> <output folder>` (temporary USERPROFILE) | `native/crates/core/src/health/tests.rs` (9 tests) |
| `native/crates/core/src/health/testdata/macro_osc.xml` (not in this folder) | a Macro with an OSC step, a Health case; kept by hand (`make_samples.py` does not write it) | none | `make_health_expected.py` |
| `native/crates/ui_shim/testdata/pictures.json` (not in this folder) | what the Device Mapping Editor's Qt picture work gives: `exact_page`, PNG bytes, `save_area` (PNG, JPG, PDF on each paper), `adjust_photo`, `matte` and `_with_key`, the eyedropper's colour (a real `QQuickWindow` and chosen pictures), `print_area` (PDF through a dialog that writes a file), the clipboard reads and `str(Path(text))`; pictures as digests, files by bytes (PDF without dates and ids), and the two photos `matte_black.png` / `matte_white.png` / `matte_small.png` | `python test/golden_files/make_pictures_expected.py <repo root> <out folder>` (temporary USERPROFILE; off-screen platform, the real clipboard is never touched) | `native/crates/ui_shim/src/pictures_ffi/tests.rs` |
| `notice_order.json` | the order, thread and moment in which `gremlin.signal` (PySide6) calls its slots: the 27 topics with three Auto subscribers sent from the main thread and from another thread (at once / after the event loop), mixed Auto, Queued and Direct subscribers, one global order for queued notices of different topics, nested sends, a raising slot, a subscriber removed or added after a queued notice was posted; the Rust notice hub must call its subscribers the same way | `python test/golden_files/make_notice_order.py [out.json]` (temporary USERPROFILE, offscreen Qt; no device or clipboard) | `test/unit/test_golden_notice_order.py`; the hub's tests in `native/crates/core/src/notices/tests.rs` (J1-B) |
| `native/crates/ui/src/backends/layout_profile/testdata/expected.json` (made here, kept with the Rust test) | the layout pages' questions to the open profile, as `rust_install._LayoutProfileBackend` answers them (`make_layout_profile_expected.py <repo> <out>`, run with the built `gremlin_ui.pyd` beside `gremlin/`; one process per faked program state of the usages generator): 8 runs of scripted calls (reads, edits, drafts, the summaries under three program states, the notes, no profile) with each call's answer or exception, the pane's mode and the profile's XML text | `make_layout_profile_expected.py` | `rs:ui::backends::layout_profile::tests::every_call_gives_python_s_answer_pane_and_profile` |

`compare.py` is the shared check: `same_xml(a_path, b_path)` and
`same_json(a, b)` return a list of differences (empty when the two mean the
same). It ignores indentation, header form, attribute order, JSON key order
and `1` against `1.0`; it does not ignore element order, attribute values or
text.

## Profile samples (`profile/`)

- `actions_all.xml`: every built-in action that a profile can save (27 types;
  `reference` is an editor placeholder and is never written) with non-default
  settings, nested containers, four modes with parents, an axis button map,
  float text in Python `str()` form (`1e-05`, `0.30000000000000004`,
  `1e+16`, `inf`), `True`/`False`, text that needs escaping.
- `devices_mixed.xml`: a stick, a throttle, pedals, the keyboard and the
  Logical Device, axis-as-button and hat-as-button virtual buttons, the
  device list, and scripts with variables (bool, float incl. `inf`, int,
  keyboard, mode, selection, string).
- `raw_xml.xml`: an action of a type this program doesn't have and macro
  steps it can't read, kept as raw XML.
- `empty.xml`: a new profile.

Not in the samples: script variables of type physical-input, vJoy,
Logical Device and OSC (they need devices or module files; their XML is
covered by the program's own tests), and a Cubic Bezier response curve.

## Regenerate (retired 2026-12-21: edit the files by hand)

History. Only when the program's file format changes on purpose (spec change):

    python test/golden_files/profile/make_samples.py

It sets a temporary `USERPROFILE`, uses the fake joystick/vJoy driver (never
real vJoy) and writes the samples again (ids are fixed, so
a re-run gives the same bytes).

## What the Rust program must pass

Check 1, MEANING (`test_load_then_save_keeps_the_meaning`): load each sample,
save it, and `compare.same_xml(sample, saved)` is empty. Layout is free.

Check 2, BYTES (`test_python_writer_reproduces_the_sample_bytes`) pins
today's Python layout (`minidom.toprettyxml`). The Rust program is NOT held to
it.

Known writer quirk Q1: raw XML kept as it was (`raw_xml.xml`) gains two blank
indented lines per tag on every save, so its byte check is `xfail(strict)`.
The Rust program should keep raw XML without that growth; the meaning check
passes either way.
