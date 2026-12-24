page: 05
section: 10

- **EDITOR-BACKEND-SLOT-PARALLEL** (open, 2026-12-24, bf/c-d9; test isolation, no behaviour change): In a parallel test run, a flow editor test can still overlap an action_editor_host test while its backend is installed (the slot is process-wide; ~900 tests apart today). D9 (816838743) empties the slot when a host test's Open goes away, under the serial lock. Fragment: `claude/program-map/fragments/bf-c-d9.md`.

page: 05
section: 10

- **EDITOR-BACKEND-SLOT-APP** (open, 2026-12-24, bf/c-d9; test isolation, no behaviour change): App tests that install the program's editors backend (editor_world.rs:406) never empty the process-wide slot; no failure seen. Fragment: `claude/program-map/fragments/bf-c-d9.md`.
