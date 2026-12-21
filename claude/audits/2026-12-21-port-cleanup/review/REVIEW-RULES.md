# Review wave (2026-12-21) — read before you start

The user (2026-12-21): "before we build the entire program at the end, we need to check the
code for maintainability and to ensure that the sweep we just did met the intent. this is to
clean out unused code, maintainability and to tidy the code. also catch any issues and fix
them along the way."

What happened today on branch act/stage2 (worktree E:\RustBuild\wt\act-stage2, read it there;
it may change while you work):
- Python program retired: reference/python, the frozen copies, generators, Python unit tests of
  old code, Python deps; gen_bridge.py retired.
- Big files split (pure moves): core library/library_copy/wiring/modules/trace/history/
  profile_model/screen_saver/device_zip/stores/updater/control/device_pack, app test_mode,
  app shell data_calls/device_calls, osc_host, library_store, os_win osc_net/osc_manager/
  screen_saver_win, drivers hidhide, actions macro_action/map_to_vjoy, ui control_layout/
  osc_layout/tools/screen_saver_window/module_model/action_editors macro/update,
  plugin_elite dispatch; window logic moved to QtObject helper parts (Main*.qml, DeviceMap*.qml,
  Elite *Logic.qml etc.).
- Clean-up: dead QML removed, QML helper copies shared (window_actions.js, value_helpers.js),
  port-only Rust removed, Python-matching helper copies merged onto core owners
  (json_value.rs, pytext, py_repr, os_errors), comments reworded, AGENTS.md rewritten,
  leftover files deleted.
- Still running (don't review these files yet; a later wave does): the action editors'
  typed-calls rework (native/crates/ui/src/action_editor*, action_editors/*,
  app/src/editor_worlds/*), the joystick claim-check move (app/src/test_mode/engine_pump.rs,
  engine_devices.rs, engine_run.rs, live.rs, input thread), and a dead-code tool pass
  (RUSTDEAD: unused public Rust items across native/ — don't duplicate it).
The sweep reports that drove the work: claude/audits/2026-12-21-port-cleanup/SWEEP-*.md.

YOUR JOB: a READ-ONLY review of your area. Change no repository file. Write your report to
E:\RustBuild\audit-port-cleanup\review\<YOUR NAME>.md. For every finding: file:line, what is
wrong, why it matters (maintainability / correctness / unused / misleading), the fix, its size
(small / medium / large), and whether the fix changes behaviour (then it needs the user). Rank
by importance. Also say what you checked and found fine, so the lead knows the coverage. No
finding without evidence; mark anything you couldn't prove as UNVERIFIED.

Safety: never run find, ls -R, grep -r, du or tree from /, /dev, /proc, /cygdrive or a whole
drive (walking /dev blue-screens this PC through the vJoy driver). Search only inside
E:\RustBuild\wt\act-stage2 (Glob/Grep tools). No cargo, no builds, no artifacts, no push,
don't start the Gremlin program. Python for scripts:
/c/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe
(pipe shell commands through E:/RustBuild/wt/act-stage2/tools/agent_log.py <NAME>).
Report your start and end clock time (`date +%H:%M`).
