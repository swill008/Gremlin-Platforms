# Parity corpus run, 2026-12-13 (PARITY-RUN)

Decision: claude/decisions.md D-J3-GATE-2026-12-13-D (one-time exception, run locally once).
Clock: started 07:53, ended 07:57.

## Result: clean

- Python program: 188 tests run, 188 passed (90 s).
- Rust program: 188 tests run, 188 passed (12 s).
- Output differences: 0. Failures on either side: 0. Known differences in tools/parity_baseline.json: 0.
- Tool verdict: "OK: 188 tests give the same outputs on both programs; 0 differ".

## Command

Sources: copy of worktree fu21-b6 (Python program, tools/parity_corpus.py, test/behaviour) in scratchpad/parity_run/src, plus
E:/.../Gremlin-Platforms/gremlin/gremlin_ui.pyd (loaded fine). Rust: copy of scratchpad/b6_app in scratchpad/parity_run/rust_app
(release build) with platforms/qoffscreen.dll added from C:/Qt/6.11.2/msvc2022_64/plugins/platforms. GREMLIN_RESOURCE_DIR=scratchpad/b6_res.

    GREMLIN_TEST_STALL_AFTER=60 GREMLIN_RESOURCE_DIR=<scratchpad>/b6_res \
      <poetry venv>/python.exe tools/parity_corpus.py --rust-exe <scratchpad>/parity_run/rust_app/gremlin_app.exe

The tool sets, for each program: fresh temporary USERPROFILE, QT_QPA_PLATFORM=offscreen, GREMLIN_OFFLINE=1, test API, fake vJoy
(guards on, GREMLIN_REAL_VJOY unset).

## Things that went wrong before the clean run (not program differences)

1. b6_app's Qt deploy has only platforms/qwindows.dll, so the first Rust launches (a 3-test trial) hit "no Qt platform plugin
   could be initialized" (a box on screen for the Rust launches, no window left by the time of the check) and the 3 trial tests
   errored at setup. Fixed in my own copy by adding qoffscreen.dll. The deployed b6_app lacks the offscreen plugin (not
   needed for the user's windowed use).
2. With a cold start the Rust program took over 10 s to answer, tripping the pytest stall guard (GREMLIN_TEST_STALL_AFTER default
   10 s) in the trial. The final run set it to 60 s; startup was then fine.

## Safety

No process of mine was left; the only gremlin_app.exe running at the end is the user's (PID 2116, started 07:50, not touched).
Nothing written in the real user folder; nothing committed.
