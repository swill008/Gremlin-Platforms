# Window parity suite

Tests of what the program's windows show and do, written so another build of
the program (the Rust port, stage J) can pass them unchanged
(D-RUST-J-WINDOW-TESTS, `claude/plans/rust-port-window-tests.md`).

Each test starts the program in **test mode** (spec 13 S32) in its own process
and drives its windows only through the control API's window calls
(`window.open`, `window.read`, `window.press`, `window.type`,
`window.screenshot`, `window.close`), as another program would. Nothing here
imports the program's code; the shared pieces with `test/behaviour` are its
`Program` (start, stop, second-copy skip) and the control API client
`tools/gremlin_mcp/mcp_ctl_client.py`.

## Running

    python test/run_tests.py test/parity_ui

One program is started per test module (about 4 s); each test then takes about
1 s. If Gremlin-Platforms is already open on the PC the tests are skipped with
a message (the program refuses a second copy). The program is
`GREMLIN_BEHAVIOUR_PROGRAM` (empty: today's Python program), see
`test/behaviour/README.md`. Off-screen, a temporary user folder, no network,
no real devices; the test stops the program it started and nothing else.

## Writing a test

Use the `program` and `ui` fixtures (`conftest.py`) and `harness.Ui`:
`ui.open(command_id, title)`, `ui.wait(title, ready, what)` (bounded polling of
`window.read`, 10 s), `ui.press`, `ui.type`, `ui.screenshot`, helpers `named`,
`texts`, `has_text`. Make the state through the API (`option.set` fills
History, `profile.load`, `run.start`, `test.send_input`), never through files of
the program. Everything a test reads and does goes into `ui.transcript`, which
`tools/parity_corpus.py` records after each test (`--tests test/parity_ui`) to
compare the two programs. Clock times are normalised there.

If a check needs a tool the control API lacks (keys, a row click, geometry,
colour, a selector), leave it out and list it in the family's entry in
`claude/plans/rust-port-window-tests.md` (section 3); the PySide6 test stays
until the tool exists.

## Converted so far

| Here | From | Not moved (tool missing) |
|---|---|---|
| `test_history_clear.py` (5) | `test/unit/test_history_clear_ui.py` | colours (W3), same-row geometry (W3), Enter answers Cancel, Esc, Ctrl+F (W1), picking the cleared row (W2) |
| `test_options_window.py` (10) | `test_option_models.py` (part), `test_options_search_model.py` (behaviour only), `test_leave_text_windows.py` (2 Options cases), `test_osc_options.py` (1) | UI scale slider (unlisted), models' hub / clamp / loggers, model-vs-QML search equality |
| `test_leave_text.py` (5) | `test_leave_text_windows.py` (Device Library 3, Module Setup 2; the file is deleted) | none |

The window tools (`window.key`, `window.click`, `window.read` details) are
used through `window_tools.py`, which keeps each in the transcript.

| `test_help_list.py` (10) | `test/unit/test_help_list.py` | the list width property and the book's topic total (QML properties) |
| `test_one_help_window.py` (6) | `test/unit/test_one_help_window.py` (2 left, TMP-57) | shortcut hints in menus (W6), a link inside topic text (W2) |
| `test_trace_tab.py` (10) | `test/unit/test_trace_tab.py` | the trace module's `ticked()` state (read from the window instead) |
| `test_live_log_view.py` (3) | `test/unit/test_live_log_view.py` | the view's scroll position (a drawn-pixels check stands in) |
| `test_diagnostics.py` (5) | `test/unit/test_diagnostics_ui.py` (2 left, TMP-57) | the Save dialog's start folder (W8), two documents' text |

Helpers beyond `Ui`: `wtools.py` (`key`, `click`, `drag`, `resize`, `set_value`, `read` with S42 details,
`wait`) and `help_view.py` (the Help window as chapters, folds and topics).

Family C, first half (FAM-4): `test_device_image.py` (10: Home card Add / Change / Remove Image, Undo / Redo, Module Setup Save and Cancel; from `test_device_image_e2e.py`, `test_device_image_setup.py`), `test_home_cards.py` (2: the red line's words, Export / Import Device in the card menu); helper `card_helpers.py` (Home cards, their menu and submenus). Left in the old files: TMP-60.

Program plugins (15 S1-S21): `test_plugins_window.py` (9 + 1 xfail): a temp copy of the resource folder (`GREMLIN_RESOURCE_DIR`) is named in `GREMLIN_TEST_PLUGINS_DIR` with `GREMLIN_TEST_PLUGINS=1`; the Plugins window (Off, Turn On question, Cancel, confirm, menu item), the example and Elite windows (fake Elite folder from the plugin's fixtures), Map to Control, Undo, save and reload with the link, and a call over its limit (Not answering). Needs the built program's resource folder with `plugins/`; skips otherwise. Tool missing: W15.

Control API batch 1 (CONTRACT-1): the helpers use the new calls and fail clearly when the program lacks one (`harness.need`, no silent fallback). `Ui.wait_for` is one `window.wait` (item, text, enabled, gone, stable, popup), `Ui.find` / `Ui.popups` / `Ui.popup_texts` use `window.find` / `window.popups`, `Ui.close_all` is `window.close_all`, `harness.idle` is `wait.idle` (in place of fixed sleeps), `harness.next_second` is `test.clock.set` (in place of the 1.1 s sleeps for saved dates), `log_mark` / `log_since` are `log.mark` / `log.since`, `library_helpers.records` is `library.list`, and `profile.get` replaces reading the saved profile file. `conftest.py` ends the program with `program.exit`. `Ui.wait` (a Python predicate) still polls, resting on `wait.idle`; a few loops that no call covers (device list shows X, a render's file time) stay, each with a comment. `test_control_api.py` (about 35 tests) and `test_control_api_exit.py` (2) test the calls themselves through `program.call`; each fails on a build without the call (`unknown_call`).

Control API batch 2 (CONTRACT-2): `test_control_api_2.py` (about 25 tests) tests the Tier 2 calls through `program.call`: diagnostics (trace, perf, threads, ping, updates, whatsnew, support.bundle), options.changed, help, devices and claims, calibration, Screen Saver Mode, device packs and Library copy, profile settings, modes, scripts, Logical and Xbox reads. Guessed argument names are constants at the top of the file. Each fails on a build without the call (`need` names it).
