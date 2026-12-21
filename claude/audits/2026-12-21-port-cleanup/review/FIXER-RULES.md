# Test fixers (2026-12-21 07:01)
- Work directly in E:\RustBuild\wt\act-stage2 (branch act/stage2). Edit ONLY your brief's files. No git commands that change anything (no commit, stash, checkout, reset): the lead commits.
- You MAY run cargo, but only your own single test, like this (cargo locks the shared build folder; other fixers wait their turn):
  `source /e/RustBuild/j3env.sh; export CARGO_TARGET_DIR=E:/RustBuild/split-rust1; cd /e/RustBuild/wt/act-stage2/native; PYTHONUNBUFFERED=1 cargo test -p <crate> --release [--features qt_base --lib] -- <test path> 2>&1 | python ../tools/agent_log.py <NAME>`
  Never cargo clean, never a whole suite, never cargo fmt on the workspace (rustfmt only your files).
- Decide what is right from the spec (claude/program-map) and the change that caused it (git log -3 -- <file>), not by making the test match whatever the code does. If the CODE is wrong, fix the code (inside your files) and say why. If fixing needs a behaviour/spec decision: STOP and report.
- Never run find/ls -R/grep -r from /, /dev, /proc or a whole drive (blue-screens this PC). Files on E: only.
- Report: cause, fix, test result line, files, start/end clock (`date +%H:%M`).
