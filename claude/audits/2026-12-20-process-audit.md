# Process audit, 2026-12-20 afternoon: why the work went in circles

Asked by the user ("you say we are doing things in a circle. I want to know why").
Facts from git, CI (`gh run list`), the agent logs and the Windows event log.

## Where things stand (17:30)

| Work | State |
|---|---|
| Release 2.0.7 (branch rust-port, pushed) | Installed on the PC at 12:15. Not published: 4 CI runs failed (12:16, 12:40, 13:00, 14:01 local time). The last failure is one ui test (`hardware_host::tests::the_qt_cases_match_python`), being checked by HWPRINT. |
| Action list (to-do 214, branch act/merge) | 45 commits since its spec. Rust tests pass; Python unit tests pass after PYFIX. The window suite showed the program did not start (fixed on act/exitfix, not yet merged); 31 Device Library and 2 OSC window failures not yet re-checked; QMLPROP adding the missing guard rule. Not installed, not pushed. |
| Store race (fix/storerace) | Fix written, not reproduced, kept aside. |

## The circles

### 1. Release 2.0.7: four CI round trips (about 2.5 hours)

| CI run | Failed on | Why it wasn't caught here |
|---|---|---|
| 2f2e2d984 (12:16) | `cargo fmt --check`: drivers/fakes.rs | The test-vJoy code arrived after the lead's last local lint; no format check before the push. |
| 5c62c3a6b (12:40) | API reference stale; one intermittent race test | The action list's spec (page 13) was merged into plugins/base, the release branch, after the reference was refreshed. |
| b05d6092c (13:00) | clippy on `gremlin_ui_shim` with qt_base | The local lint script lints a list of crates that leaves out `gremlin_ui_shim`; CI lints it. |
| 564571ca6 (14:01) | one ui test (print page sha1) | The local CI mirror was stopped before its last step (the ui/ui_shim tests) to free the build folder. |

Root causes:
- **The local checks were not CI's checks.** Each push fixed the last failure seen, then waited 37 min for CI to find the next one.
- **Release and next-build work shared one branch.** plugins/base is what was pushed as rust-port, and the next build's spec was merged into it while the release was in CI, which broke the release's reference check.
- **A check was cut short to save time** (the mirror's last step), and that step was the one that failed.

### 2. Action list: failures found in layers

A change to every window (about 670 actions, 18 agent branches) was written without building or loading the program, then merged at the end. Each check stops at its first kind of error, so each run showed only the next layer:

1. Integration gaps between agents written against a core that didn't exist yet: the 21-item sweep.
2. 4 compile and lint rounds.
3. 18 Rust QML tests: the test rig's controls lacked the new properties.
4. 8 Rust and 14 Python tests pinning old source text.
5. The program did not start at all (a plain AbstractButton given `actionId`): 284 window-test errors. The guard checked that controls HAVE an action, not that the type CAN hold one, and nobody started the program before the window suite.

Root causes:
- **No early "start the program and open every window" check.** The cheapest test that would have caught item 5 in seconds ran last, inside the slowest suite.
- **Too large a batch merged at once.** Building after every few branches would have shown items 2-5 earlier and smaller.
- **Agents couldn't run QML** and wrote it blind; the brief didn't require a load check.

### 3. The freeze (about 2 h 40 min lost)

At 14:24-14:30 three fixers started window tests (each starts program copies) while QMLPROP compiled. The lead's log stops at 14:34:47; nothing reached the session until the restart at 17:16. Windows logged no memory warning (event 2004), no app crash and no display-driver reset; the system log is silent from 16:14 to the forced shutdown at 17:00:06. The PC has 63.5 GB RAM and a 67.5 GB commit limit (4 GB page file). The cause is very likely the test load (the PC's limit is one heavy test load at a time, recorded after the 2026-12-12 freezes), not proven.

## What changes now

1. **One branch per thing.** Release fixes only on the release branch; the next build on its own branch; nothing of the next build is merged into the release branch while it is in CI.
2. **Push only after the full CI mirror** (`E:\RustBuild\ci-mirror.sh`, every Rust step of ci.yml, to the end) and the Python checks CI runs. No cut-short checks before a push.
3. **Start the program first.** After every merge, start the built program in test mode and open every window before any suite; add that as a test.
4. **Smaller merges.** Build and start the program after every 2-3 agent branches, not after all of them.
5. **One heavy job at a time**, with the memory watch (warn below 8 GB free, stop the lead's jobs below 6 GB).
