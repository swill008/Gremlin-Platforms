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
`gremlin_ctl/client.py`.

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
