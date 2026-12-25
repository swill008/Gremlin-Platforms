# PKGCHECK-T9 (17:56-17:59, read-only)

Verdict: no packaging, deploy or manifest change is needed for the new QML/JS files. Every list is by folder or pattern. The only name-based mentions of the removed FlowLane.qml are one test table and comments.

## Packaging paths (all by folder)
- tools/package_native.py:116-124 DATA_DIRS includes "qml"; :450-451 shutil.copytree(root/"qml") copies the whole folder. FlowGrid, FlowGuides, flow_snap.js, FlowFrames, FlowFrame, flow_frames.js, FlowModeTag and FlowItems ship automatically.
- tools/package_native.py:671-672 rmtree(out) before packaging, so dist/gremlin_platforms is fresh and holds no FlowLane.qml unless the source tree has it.
- tools/deploy_batch.py:154-158 build_resources: copytree(repo/name) for the same DATA_DIRS. No explicit QML list. REQUIRED_QML (:44) names only Qt modules. NOTE: it uses dirs_exist_ok and never deletes, so a reused res folder keeps an old FlowLane.qml (harmless, unused). /e/RustBuild/stage1-trial9-deploy does not exist yet, so the first run is clean. Delete E:/RustBuild/stage1-trial9-deploy/res first if it is ever re-run.
- stage1-trial9-build.sh and stage1-inst-t9.sh: no QML names; both call deploy_batch.py / package_native.py from WT (the final worktree), so they pick up whatever qml/ holds there.
- resources.qrc (8 lines): only icons and the BootstrapIcons font, no qml. No qmldir exists in qml/ (loose files, decision 3a), so no module list to edit.
- native/crates/ui/build.rs:229 QML_ROOTS = folders; compile_qml (:304, qml_files_below :365) walks every .qml. New files are compiled automatically and the removed one drops out. test/unit/test_qml_compiled.py:73-75 only checks the roots equal DATA_DIRS.

## Manifest check (stage1-inst-t9.sh, test_package_manifest.py)
- tools/package/required_files.txt:57 "dir qml" (directory only; :60 one named QML, action_plugins/chain/ChainAction.qml). It does not list or compare individual qml files, so it neither requires the new files nor fails on the removal. It will pass. It does not prove the new files shipped.
- Optional check after packaging (not needed for the pass): ls dist/gremlin_platforms/qml | grep -E "FlowGrid|FlowGuides|flow_snap|FlowFrames|FlowFrame\.|flow_frames|FlowModeTag|FlowItems" (8 names), and confirm FlowLane.qml is absent.
- test/unit/test_program_map_covers_files.py:95,125 requires every qml/*.qml and *.js file on the program map. Each new file needs a map entry (the pf9/t9map job) or the test fails.

## Name-based mentions of FlowLane (the lead edits at the final merge)
1. test/unit/test_sharp_text.py:38 `"FlowLane.qml": 1,` in _CHART_TEXT. When FlowLane.qml is deleted, `(_QML / name).read_text` fails with FileNotFoundError. Remove the line. Replace it with the Text count of the new band-less files only if they draw chart Text (e.g. FlowFrame.qml, FlowModeTag.qml); count the real renderType lines first. Check the test body (:60-80) for how the table is used.
2. qml/FlowCanvas.qml:78 comment "(FlowLane)" and :831 `delegate: FlowLane {`. On pf9/t9g this is still live. pf9/t9c (no-bands) must have removed the delegate (it has no FlowLane.qml and its tst_flow_canvas.qml comment says the bands are gone); verify with `git grep -n FlowLane -- qml` on the final tree: expected zero hits, or a comment fix.
3. native/crates/core/src/flow_layout.rs:263 doc comment mentions `qml/FlowLane.qml` (comment only; reword to the chip's new home).
4. test/qml/gremlin_style: tst_flow_central_gates.qml:7, tst_flow_chart_marks.qml:5, tst_flow_connection_value.qml:4 are comments. tst_flow_connection_value.qml:4 says the test runs "through the real qml/FlowCanvas.qml and qml/FlowLane.qml", so check it still passes without FlowLane. tst_flow_lane_words.qml (name "FlowLaneWords") may instantiate FlowLane; run `git grep -n "FlowLane {" -- test` on the final tree. If it does, it must be rewritten or removed with the lane.
5. Docs only (not code): claude/program-map/16-binding-flow.md (7 mentions), fragments pf9-*.md, claude/plans/2026-12-23-binding-flow-stage1-contract.md. The pf9/t9map job handles these; the test only requires the map to cover files that exist.

## Result for the question
- Trial 9 program folder (deploy_batch) and installer (package_native + installer script): they will carry the new QML/JS files and omit FlowLane.qml, provided the final worktree has FlowLane.qml deleted (git rm) and the new files committed. Nothing in tools/, installer/, native/ or resources.qrc needs a name added.
- Required edits at the final merge: item 1 (a test would fail) and item 4 (a QML test may break); items 2, 3 and 5 are cleanup.
