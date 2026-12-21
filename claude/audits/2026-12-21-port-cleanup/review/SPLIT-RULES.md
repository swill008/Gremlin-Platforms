# Split wave (2026-12-21 07:15) — read before you start

User, 2026-12-21: "split the big files too" ... "we should be able to split them by what they
contain yes? that way its best for maintatinablitiy in the future". Rule now in .claude/CLAUDE.md
"Files stay small and split by subject" — read it.

1. Read and follow E:\RustBuild\audit-port-cleanup\RULES.md (safety, live log through
   tools/agent_log.py <NAME>, NO cargo, change control, Spec line, program map, no
   temporary/dead code). Your worktree: E:\RustBuild\wt\<branch>, cut from f8891b5b1.
   No git stash/checkout/reset/rebase; one commit at the end
   (`Spec: none (no behaviour change)`, ending with
   `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`).
2. Split BY SUBJECT: read the whole file, list its subjects (a type and its impl, a family of
   calls, helpers of one kind, a data table section), and give each subject its own file in a
   folder named after the original (`foo.rs` + `foo/<subject>.rs`, or `foo/mod.rs` style as
   the crate already does). Tests split along the same subjects (`foo/tests/<subject>.rs` or
   `foo/<subject>/tests.rs`). Never cut by line count alone. The size sweep's suggestions per
   file: claude/audits/2026-12-21-port-cleanup/SWEEP-SIZE.md ("Detail per file") — follow them
   where they fit the file as it is now.
3. Pure moves: no logic change, no renames visible outside the module, same public paths
   (`pub use` re-exports in the root where needed), same test names and counts. A big
   `impl X` may be split across files (`impl X` blocks in each subject file). Visibility:
   items used across the new files become `pub(super)`/`pub(crate)`, never wider than needed.
   cxx-qt bridges: the `#[cxx_qt::bridge]` module stays in one file; the Rust `impl` of the
   qobject can move to subject files; new files with a bridge must be listed in the crate's
   build.rs (check how other split bridges did it).
4. Limits: every resulting program file under 1,500 lines (aim well under 1,000); test files
   under 2,000. Report each file's line count before/after.
5. QML: split into components/JS files by subject as last night's QML splits did (e.g.
   VkbRigEditor.qml → 9 QML + 3 JS). Each new QML file must be registered where the others
   are (qml.qrc / CMake / build.rs resource list — check). Check on a copy of
   E:\RustBuild\act-stage2-deploy with your qml/ overlaid (RULES.md / GAPFIX-RULES.md: QML
   changes) that the window opens with no QML warnings, and take before/after screenshots of
   the window (off-screen, the deployed copy) — report the pairs' paths.
6. Program map: every new file goes in section 2 of its page
   (test/unit/test_program_map_covers_files.py), the old line updated with its new size. Run
   that test, test_docs_index_covers_files.py and test_temporary_code.py before committing.
7. Report: per original file the new files with line counts and subjects; anything you are
   unsure compiles (file:line); start/end clock.
Never run find/ls -R/grep -r from /, /dev, /proc or a whole drive (blue-screens this PC).
