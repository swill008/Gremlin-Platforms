# Handover: several configurations per device in the Library (2026-12-19, 06:13)

Read this first after a restart; the newest handover wins. The user stopped the work at 96 % of their usage: "we need all work to be saved and the handover to be saved. do it as soon as we can stop cleanly." Continue when they say so.

## Finished (2026-12-19, 06:57)
All steps below are done: cfg/active and cfg/app finished (the active mark keeps which never-saved profile it came from, `bindings_home`, Undo follows only that profile's first save), all branches merged into cfg/base and cfg/base into rust-port (merge 56891c220); checks: full Rust run (4,722 tests), Python checks (1,845), window tests (9 new, 23 Library, 143 others), the two replays re-recorded and read; the three "wip speed" commits reworded with Spec lines (user: "a"); window test 2 fixed by the user's answer "keep the program as is and fix the test" (decision D-LIB-CONFIGS-GONE on page 10). Installed as 2.0.6 (installer kept at E:\RustBuild\cfg-deploy3\Gremlin-Platforms-R2-2.0.6-Setup.exe, backup at E:\RustBuild\backup-2026-12-19-configs) and checked live. New to-dos: 209 (the message line shows internal file names, older than this feature) and 210 (the Overview tab's word is cut off at the user's scale). Nothing pushed or released: that waits for the user's word. The old session's transcript is C:\Users\Stacie\.claude\projects\E--Users-Stacie-Documents-GitHub-Gremlin-Platforms\6e4e7d22-a82a-4c54-b88d-c0f1f2bc03b4.jsonl.

## Where things stood at 06:13
- 2.0.6 is released and is what the user's PC runs (they updated with the updater). Nothing of this work is installed, pushed or released.
- The feature (D-LIB-CONFIGS, the user: "go ahead and build it", "use the small button row") is built and works in the real program. All of it is on `cfg/base` (worktree `E:\RustBuild\wt\cfg-base`, commit e8196b408), NOT merged into `rust-port`. Decisions: PLAN.md and CONTRACT.md in `claude/plans/2026-12-19-library-configurations/` on cfg/base (older copy here); spec 10 S72-S82; reviews and their state in `claude/audits/2026-12-19-library-configurations/REVIEWS.md` on cfg/base.
- `rust-port` here holds only the plan, spec, contract and records (commits are local, 4+ ahead of GitHub).

## Not merged yet (each committed on its branch, worktree of the same name under E:\RustBuild\wt)
| Branch | State | What is left |
|---|---|---|
| `cfg/contents` | committed, finished code (e9ba0fbca), cfg/base merged in; its last core test run and clippy were cut off | run `cargo test -p gremlin_core --lib`, clippy; has to-do 206 (Home cards walk the profile several times); check the guard test is there and no timing logs are left |
| `cfg/active` | WIP, not compiled | two never-saved profiles told apart: `Active.model`, `ProfilePort::open_model()`, shared `library_copy::bindings_home(profiles, mark) -> BindingsHome {path, own}`; `note_profile_renamed` gets a third argument (model); callers in app library_host.rs follow_renames and library_host/tests.rs; tests on the real LibraryBuild + Profiles |
| `cfg/app` | WIP, not compiled | stale caches: now_stamp uses bindings_home like current_pack; memo.contents cleared on ModuleFilesChanged / DeviceNamesChanged; failures not cached; memo.pictures bounded; tests |
| `cfg/tfix` | WIP, never passed yet | test/parity_ui/test_library_edits_kept.py: program tests for the reviewed faults; to be run on a build with all of the above |

## Left, in this order (no new review round: small finds go to the to-do list)
1. Finish cfg/active, then cfg/app (it uses its function); merge contents, active, app, tfix into cfg/base.
2. `bash /e/RustBuild/cfg-check.sh` (fmt, clippy; was clean on cfg/base before the last merges), then `cfg-build.sh` (program into E:\RustBuild\cfg-deploy3; it has no finished build yet, cfg-deploy2 is the last good one, 05:01).
3. Two recorded-answer replays in app library_owners fail since the fixes of the first review (library.json and History text changed on purpose): re-record with `GREMLIN_RECORD_GOLDEN=1` on the app library tests and READ the diff of test/golden_files/library_*_expected.json against the spec (the earlier re-recording was read and is right).
4. Full runs: `cfg-run.sh` (Rust), `cfg-py.sh` (Python, lint), `cfg-win.sh` (window audit and test/parity_ui). Last results: Python 1844 passed on the first build; all 23 new and 36 existing Library window tests passed on cfg-deploy2; core library tests 230 passed.
5. Look at the pages once on the final build (pictures: E:\RustBuild\cfg-shots, E:\RustBuild\tmp\lwin; scripts E:\RustBuild\tmp\shots.py, test_zz_map.py).
6. Installer (as the sharing batch: package, ISCC; version stays 2.0.6), back up `C:\Users\Stacie\Gremlin Platforms` to E:\RustBuild\backup-2026-12-19-configs, install with the profile stopped, check live. The user approved building and installing.
7. Merge cfg/base into rust-port, commit records (timings rows, this file), remove the cfg-* worktrees and branches. No push and no release without the user's word.

## Tell the user when it is ready
Choices made by the lead, told to them, not objected to: "Save my edits as a new configuration" names it "X (edited)"; deleting the active configuration leaves the stick as it is; the autosave limit never removes the active one; double-click still opens Copy; Replace keeps the old contents as "Autosave: before replacing “X”"; Delete Device and Clear Setup clear the active mark. Speed with 1,024 bindings: opening the profile about 1.5 s before, 0.4 s now; Save about 0.5 s (0.2 before); Make Active with edits about 1 s plus 1.3 s while Home updates.

## Facts worth keeping
- The "freeze" in tests was the control connection: the program closes one that is silent for 2 minutes (core control.rs IDLE); the test harness is fixed on cfg/base.
- UI scale counts only at program start; builds take turns on one lock, so keep few agents building.
- Before removing a worktree, check that its agent has ended.

## Other sessions and ideas
- To-do 205 (on cfg/base): plugins that read other programs' keybinds (DCS, Star Citizen, Elite Dangerous), record only here. It is discussed in another session, "Handoff document review (fork)"; `E:\RustBuild\wt\plugins-study` belongs to it: don't remove it.
- An online repository of devices is put off by the user: "I want to keep it local for now".
