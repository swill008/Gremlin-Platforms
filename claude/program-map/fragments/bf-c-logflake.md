page: 13
section: 10

- **WAIT-IDLE-WORKER-JOBS** (open, 2026-12-24, bf/c-logflake; S250, 13 S123): `wait.idle` doesn't wait for a window's worker-thread jobs (the Log Files window's Empty, Clear and listing run on a worker, as the Diagnostics window's do), so a test must wait for the job's own message (for Log Files, `logFilesMessage`: "qt.log emptied."); `test/parity_ui/test_log_files_window.py::test_empty_asks_first_then_empties_the_log_in_use_in_place` read the file after `wait.idle` and failed once under load (idle returned in 2 ms, the file was empty 0.1 s later). `wait.idle` is not changed. Fragment: `claude/program-map/fragments/bf-c-logflake.md`.
