# Control API gaps seen from the tests (A-TESTS, 2026-12-19, read-only analysis)

Read: PROPOSAL.md, test/parity_ui (harness, wtools, window_tools, helpers, all test files by grep and spot reads), test/behaviour (harness, test_osc). Tests already have a `test.*` family (test.reset, test.plug / unplug / plug_keyboard, test.send_input, test.read_outputs, test.step_clock, test.fire_timers, test.answer_dialog, test.clipboard, test.set_driver, test.osc_loopback, test.set_windows / set_scans, test.send_wake_press, test.read_tray, test.display_on_report). Proposal names below are the approved ones; NEW names are not in the proposal. Time figures are counted from the sleeps and poll loops in the code, not measured.

## 1. Workarounds in today's tests

| # | Where (file:line) | What the test does | Command that makes it direct | Saves |
|---|---|---|---|---|
| 1 | test_library_configurations.py:120,167,226,303; test_library_edits_kept.py:88,168,269 | `time.sleep(1.1)` so two saved setups get different dates (time stamps have 1 s resolution) | NEW `test.step_clock` already exists for the timer clock; extend it to the wall clock used for saved dates: NEW `test.clock.set` / `test.clock.advance` (dot style) | about 1.1 s x 7 = 8 s per run; removes a flake when the second ticks over |
| 2 | test_library_configurations.py:206,330,334,341; test_library_edits_kept.py:342; test_library_configurations.py:588 | `sleep(1.5-2.0)` to prove something did NOT happen (no "Edited" label, no change after a file write) | `wait.until` with a settle form: NEW `wait.idle` (waits until the program's queued work, file watcher and debounce timers are empty) | about 12 s per run; also makes the "nothing happened" checks reliable instead of "nothing in 1.5 s" |
| 3 | test_screen_saver_window.py:264; ssm_helpers.py:149-153 | Waits 1.5 s for the settings file debounce, then stops and restarts the program to prove the settings persist | NEW `settings.flush` (write pending settings now); NEW `program.reload_settings` (re-read the saved state without a process restart) or approved `program.restart` | 1.5 s plus about 4 s of process start per restart; 3 restart sites (also test_library_configurations.py:89-99, test_share_devices.py:753) |
| 4 | test_library_configurations.py:89-99 (`restart`), :338 | Closes windows, stops the process, starts a new one, replugs, reloads the profile, polls for the wires | approved `program.restart` (keeps the home folder) plus NEW `test.restore_state` below | about 5-6 s per restart and a window for startup races |
| 5 | library_helpers.py:45-59 (`record_of`), test_share_devices.py:971-974, test_library_*.py `rec_of` calls | Reads `device library/library.json` from the home folder, so the test knows the file layout and races the writer | approved `library.list` (+ NEW `library.get` for one device's setups, active key, edited flag) | removes a file-format dependency (the Rust port may change it); removes `sleep` waits for the file to be written |
| 6 | pack_helpers.py:208-227 `write_device`, :136-141 profile write, test_share_devices.py:864-878 `device_hex_of`, :619-664 (logical module.json read and written by hand) | Writes and reads module and profile files in the data folder, then waits for the program to notice | NEW `modules.list` / `modules.get` (id, name, folder, nodes) and NEW `modules.write` (test mode: place a module file and rescan); approved `program.paths` for the folders | about 1-3 s of waiting per case; removes the file-format dependency |
| 7 | test_share_devices.py:726-735 `log_mark` / `log_since` | Calls `log`, then reads the log FILE by path and byte offset | approved `log.mark` plus NEW `log.since` (lines after a mark, filtered by text) | removes a file read; no race with the log writer |
| 8 | test_share_devices.py:684-692 `start_run`, :826-828, :956 | `run.start`, then polls `state` up to 5 s, `sleep(0.5)`, `test.reset`; "nothing happened" checks use `sleep(1.0)` | approved `wait.until` (e.g. `state.run == true`) and NEW `wait.idle`; `run.start` with `wait: true` | about 0.5-1.0 s per call, 3-4 uses per test in this file (about 60 tests) |
| 9 | test_share_devices.py:696-719 `press`; :693-697 `vjoy_down` | Presses a button with `test.send_input`, polls `test.read_outputs` every 0.1 s up to 4 s (0.8 s window when no output is expected), then `sleep(0.2)` after release | approved `input.simulate` returning the resulting outputs; approved `outputs.recent` | 0.2 s fixed per press plus the 0.8 s "expect nothing" window; removes polling |
| 10 | test_share_devices.py:950-962 | Unplug, `sleep(1.0)`, replug, then reads the main window for 4 s to prove a question does NOT appear | NEW `test.plug` result with `settled: true`, or `wait.idle`; approved `window.popups` (empty list = no question) | about 5 s per case |
| 11 | test_help_list.py, test_one_help_window.py:36-43, test_device_pack_window.py:112-137 and 523, card_helpers.py:51-124, pack_helpers.py:161-566 | Polls `window.read` every 0.1-0.2 s for a menu head, a submenu head, a popup row, then clicks; `sleep(0.5)` after a submenu click | approved `window.popups` (what is open now) and `window.wait` (until a named item or popup appears); NEW `command.run` for menu entries by id so no menu is clicked at all (the Home card menu entries have ids) | roughly 0.5-2 s per menu step; about 20 helper loops; the largest source of timing flakes |
| 12 | test_device_image.py:242 | `sleep(2)` to be sure a render is not started (file mtime unchanged) | NEW `jobs.list` (background jobs running: renders, scans, file writes) or `wait.idle` | 2 s per run, and the check becomes exact |
| 13 | test_library_edits_kept.py:336-343; wtools.py `click_when_still` | Drags a scrollbar by pixel, waits 2 s for a refresh; `click_when_still` needs three equal reads to avoid clicking a row that is moving | NEW `window.scroll` (item, to) and `window.animations_off` (test mode: no animations, so the first read is final) | about 2 s and the three-read polling; removes a whole class of "row moved under the click" flakes |
| 14 | test_options_window.py:45-56, :285; test_live_log_view.py:155-165 | Reads the window every 0.3 s until two reads are equal ("settled") or a fixed second passes | `window.wait` with `stable: true` (window.read twice, equal, no pending QML changes) | about 0.3-1 s per page; test_options_window has about 10 page switches |
| 15 | test_test_tools.py:55-75, test_one_help_window.py:36-43 | Polls `log` text for "no answer" or `state.profile` for a file name after `command.run` | approved `wait.until` on `state` / `log` and `events.tail`; NEW `command.run` with `wait: true` returns when the command's work is done | 0.1-1 s per call; about 12 call sites |
| 16 | test_share_devices.py:132-135, 548, 753; test_plugins_window.py:192-204; conftest.py:24 (one program per module) | Builds a second `Program` with its own home folder, because state left by one test would leak into the next | NEW `test.restore_state` (reset to a clean first-run: profile, library, modules, options, history, windows, plugins), NEW `test.snapshot` / `test.restore` | about 4 s per process start (about 8 processes per full parity run) and the ability to run one process for all tests |
| 17 | test_plugins_window.py:134-142; ssm_helpers.py `mode`; test_share_devices.py:658 (profile text read) | Reads `plugins-state.json`, a profile XML file and settings from the data folder to assert saved state | approved `plugins.list` / `plugins.snapshots`, approved `profile.state`, NEW `profile.get` (the saved file's text or a decoded form) and NEW `settings.get` (all persisted settings) | removes direct file reads in 6 files (the files themselves are the parity corpus, so the Rust port may write another layout) |
| 18 | window_tools.details / wtools.read: every wait is a poll of the whole item list | Polling the full `window.read` for one item (hundreds of rows per read) | approved `window.wait` and NEW `window.find` (one named item, with details) | less JSON per poll; about 30 percent of the 10 s waits in the corpus |
| 19 | harness.py:90-95 `close_all` | Polls `window.list` for up to 5 s until windows are gone; windows that ask first stay | NEW `window.close_all` (test mode, answers any "save changes?" with No, returns when empty) | 0.1-5 s per test (runs after every test) |
| 20 | test_screen_saver_window.py:254-270; test_share_devices.py:753 | A crash is imitated by stopping the process, with no quit | NEW `program.crash` (test mode: exit without saving) | removes the need to kill and restart a process for crash tests |
| 21 | test_library_configurations.py:97, pc.replug (`test.plug` x N), test_edit_unplugged.py | Every test re-plugs the fake stick, reloads the profile, waits for wires | NEW `test.fixture` (load a named start state: devices plugged, profile, library) | about 1-2 s per test, and a long block of setup repeated in about 40 tests |

## 2. NEW commands not in the proposal (dot style)

State reset and snapshots (the largest gap: parity tests start a process per module, and `test.reset` resets only input state):
- `test.restore_state` : a clean first-run state without a restart: profile closed, library, modules, options, history, plugins, windows (all but main closed), unplugged devices, clock back to real.
- `test.snapshot name` / `test.restore name` : keep and bring back the whole user state (the data folder plus option values plus open profile), so a test or a group of tests starts from a prepared state in milliseconds.
- `test.fixture name` : load a named start state (stick plugged, profile loaded, library seeded).
- `program.crash` : exit with no save (test mode).
- `program.reload_settings` : re-read saved settings and the data folder as at start, without a process restart.

Settings:
- `settings.get` / `settings.snapshot` / `settings.restore` : all persisted settings (not only `options.list`), plus window positions.
- `settings.flush` : write pending settings and the library now (ends the 1 s write debounce).
- `options.reset` : all options to defaults, or one group.

Waiting:
- `wait.idle` : wait until the program's queued events, debounce timers, background jobs (renders, file scans, History writer) and QML pending changes are empty. One call replaces most `sleep(1.1-2.0)`. Needs a bounded timeout (program thread rules: bounded waits).
- `jobs.list` : the background jobs now running (name, started, progress).
- `command.run` argument `wait: true` : returns after the command's queued work is done; `run.start` / `run.stop` / `profile.load` likewise.

Clock (test mode):
- `test.clock.set` / `test.clock.advance` : the wall clock used for saved dates, History lines, "5 minutes ago" text; `test.step_clock` covers only timers today. `test.clock.freeze` for stable screenshots and normalised transcripts (removes the `normal()` regex in harness.py).

Clipboard (test mode):
- `test.clipboard` exists; add `clipboard.get` / `clipboard.set` in normal mode (read-only comparisons of Copy / Paste commands) and `test.clipboard` option to keep the real clipboard untouched (the memory rule: a test wiped the real clipboard).

Windows and screens:
- `window.close_all` (see row 19), `window.find` (row 18), `window.scroll`, `window.animations_off`.
- `window.screenshot` argument `item` : screenshot of one named element, not the whole window (needs an item crop and an optional scale). Also `window.screenshot` returning the image data (base64) so a test needs no temp path.
- `window.focus` / `window.focused` : set and read the keyboard focus item (today only in `window.read` details).
- `window.tooltip` : the tooltip text for an item (no hover plus screenshot).
- `window.theme` / `ui.scale.set` (test mode) : switch theme or UI scale to run the same page at 100 / 200 percent without the options window.
- `window.accessibility` : names, roles and states per item (the accessibility tree), the one thing a screen reader gets.

Menus and commands:
- `menu.read` / `menu.open id` : the menu bar and context menus as data (items, checked, enabled, shortcut), replacing the popup-clicking loops in row 11.
- `commands.enabled` : which command ids are enabled now (the greyed-out state; today a test clicks and sees nothing).

Data (instead of file reads):
- `modules.list` / `modules.get` / `modules.write` (test), `library.get`, `profile.get`, `history.list` approved, `files.watch` (test: tell the program a file changed and wait for the reload, replacing "write the file, sleep 2 s").

Assertion helpers:
- `assert.state path expected` and `assert.window item expected` : a check evaluated in the program with a clear message (saves a round trip per assert in `wait`-heavy tests).
- `errors.list` and `errors.clear` : warnings, QML errors and unhandled exceptions since the last clear (approved `window.errors` covers QML only); test teardown fails if any appear.
- `log.since mark filter` (row 7) and `log.clear`.

Input realism:
- `test.send_input` extended: `hold` (milliseconds) and `sequence` ([press, wait, release]) so the test does not need a sleep between press and release; `input.simulate` with the same arguments.
- `test.plug` with `settled: true` (returns when device list, library and windows have reacted).

## 3. Most valuable 10 (ordered by time and flake saved across the corpus)

1. `wait.idle` (plus `wait: true` on commands): replaces about 25 fixed sleeps of 0.5-2 s, and makes every "nothing happened" check exact. Largest single saving in the library and share tests.
2. `test.restore_state` / `test.snapshot` / `test.restore`: one process for the whole suite instead of one per module (and one in the plugins and share tests); about 4 s saved per process, plus no state leaking between tests.
3. `test.clock.set` / `test.clock.advance` (wall clock): removes the 1.1 s sleeps (7 sites), the clock-time normalising in the transcript, and the second-boundary flake.
4. `program.restart` (approved) with `settings.flush` / `program.reload_settings`: replaces three hand-made restart helpers and a 1.5 s debounce wait each.
5. `window.popups` and `menu.read` / `window.wait` (approved plus menu read): replaces about 20 menu-polling loops with clicks and 0.2-0.5 s sleeps; the main cause of menu flakes.
6. `library.list` / `library.get`, `modules.list` / `modules.get`, `profile.get`, `settings.get`: stops six test files from depending on file layouts, which matters for the Rust port (the layout may change; the commands will not).
7. `input.simulate` (approved) returning outputs, with `hold` and `sequence`: removes the press, poll, release, `sleep(0.2)` helper and its 0.8 s "nothing expected" window.
8. `log.mark` (approved) and `log.since`: removes direct log-file reads and offsets.
9. `window.close_all` and `errors.list`: faster teardown after every test, and any QML warning or exception becomes a test failure with no extra code.
10. `window.screenshot` with `item` and `animations_off` (plus `window.find` and `window.scroll`): per-element pictures for the mock-up comparison, no "row moved under the click" flakes, no three-read `click_when_still`.

Not on the list but cheap: `window.focus` / `tooltip` / `accessibility` (new checks, not savings), `commands.enabled`.

Safety notes: every NEW test-mode command (`test.*`, `window.animations_off`, `files.watch`, `program.crash`, `modules.write`) must be refused outside test mode, as the proposal already requires for `input.inject` and `device.fake_*`. `wait.idle` and every `wait: true` need a bounded timeout and an error code, not an open wait.
