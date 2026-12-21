# SWEEP-TOOLS: tools/, .github/, installer/, packaging, top-level files, working docs, Help

Read-only audit of E:\RustBuild\wt\act-stage2 (branch act/stage2), 2026-12-21, start 04:44, end ~04:52.
Paths are relative to that tree. Nothing was changed. "OK" = checked, nothing to do.

Already in flight (not reported as new): pyproject/poetry.lock dependencies (PYDEPS), program-map clean-up (MAPFIX),
test_installer_drivers.py repoint, reference/python deletion, tools/pyright_baseline.json refresh.

Counts: Group 1 tools 9 | Group 2 CI/installer/packaging 8 | Group 3 docs 17 | Group 4 config 7 | Group 5 other leftover files/folders 7. Total 48.

---------------------------------------------------------------------------------------------------

## Group 1. Port-only or Python-era scripts in tools/ and elsewhere (9)

Method: every tools/*.py checked for `import gremlin/dill/vjoy/...` (none do), for references from CI, tests, native, docs.
No script imports the old `gremlin` package; all can still run (stdlib/ctypes), except qt_pause_test.py (needs PySide6).

| # | File:line | Finding | Run by anything? | Verdict |
|---|---|---|---|---|
| 1.1 | tools/qt_pause_test.py:19 (`from PySide6 import QtCore, QtGui, QtQuick`) | One-off probe from the Python-era Screen Saver Mode freeze hunt (SSM-MAIN-THREAD-PAUSE). Only PySide6 user left in tools/. If PYDEPS drops PySide6 it cannot run. | Nothing (only claude/program-map/12-screen-saver-mode.md:283 and old plans name it) | REMOVE (or keep only if the user wants the SSM hunt reproducible; then it needs a Rust equivalent) |
| 1.2 | tools/monitor_keep_off_test.py (whole file, 192 lines) | One-off probe (2026-11) used to prove "keep the displays off" for Python SSM. ctypes only, still runs. | Nothing in CI/tests; named in program-map 12 lines 34, 301, 303 as history | REMOVE, or keep as a documented manual probe (decision for the user: Rust SSM exists in native/crates/app/src/ssm.rs) |
| 1.3 | tools/monitor_keep_off_test.log (tracked, 11:56 timestamps) | A committed output of that probe. Not source. Earlier plans said "do not commit it". | Nothing | REMOVE (also add to .gitignore if the probe stays) |
| 1.4 | tools/latency_report.py:9,15,343,371-420,435,452 (`--legacy`, `legacy()`) | `--legacy` pairs RAW/WIRING/OUTPUT lines "for logs made before Timing existed" = Python-era logs. Program is unreleased, no such logs exist to read. Also test/unit/test_latency_report.py:115 tests it. | tools used by hand; test_latency_report.py | REMOVE the `--legacy` mode and its test, keep the rest (the Rust trace writes TIMING lines) |
| 1.5 | tools/fetch_drivers.py:12 | Docstring: "second copy of gremlin.drivers.DRIVERS' (and RUNTIME's) hashes". `gremlin/drivers.py` is being deleted with reference/python; the pins are now the only copy. | release-exe.yml, build_installer.ps1, README, RELEASING | REWORD (say the pins here are the source) |
| 1.6 | tools/qt_fetch.py:12 | Docstring: "The Qt version must be the one PySide6 runs (python -c "from PySide6 import ..."". No PySide6 any more; the version is the one in native/ and ci.yml. | ci.yml, release-exe.yml, README | REWORD |
| 1.7 | tools/package_native.py:4 | Docstring "(stage I; not yet wired into CI)". It is wired: ci.yml job `package` and release-exe.yml run it. | CI, README, RELEASING | REWORD |
| 1.8 | tools/package/required_files.txt:27 | Comment "Python read these through PySide6 (D-J3-QT-IMAGEFORMATS)". Past tense is right but names the retired program; shorten to what Qt needs them for. | package_native.py, installer script | REWORD (minor) |
| 1.9 | tools/gremlin_mcp/pipe_wire.py:3-6 and the Rust twins native/crates/core/src/wire.rs:4, native/crates/os_win/src/pipe.rs:4 | pipe_wire.py itself is live (test_ctl_client.py, mcp_ctl_client.py use it). But the Rust files call it "gremlin/pipe_wire.py" (deleted path) and say "Rust twin". test/golden_files/pipe_wire_handshake.json:2 says the same. | yes | KEEP the script; REWORD the three comments to `tools/gremlin_mcp/pipe_wire.py` (native/ is outside my area; passed on) |

OK (kept, live, no Python-program ties): agent_log.py, ci_test_times.py (CI times, used by run_tests.py), collect_licences.py (Rust crate licences),
control_api_reference.py (guard test), deploy_batch.py, elite_catalog_to_table.py (plugin data), osc_send.py (hand sender to the Rust program; imports python-osc lazily, PYDEPS to confirm),
pyright_baseline.py (+ .json refresh in flight), release_body.py, resolve_freeze.py (dbghelp via ctypes, used with Rust .pdb), tools/vm-test/ (no Python-program text found),
tools/gremlin_mcp/{server,mcp_ctl_client}.py, tools/package/{python_stdlib,qt_keep}.txt (embedded Python for user scripts is real).

Not found anywhere: migration helpers, Python-vs-Rust comparers, golden makers, PyInstaller/nuitka specs, `.spec` files (already gone from tools/ and the root).

---------------------------------------------------------------------------------------------------

## Group 2. CI, workflows, installer and packaging lists (8)

Checked: .github/workflows/{ci,pylint,release-exe,gh_pages}.yml, installer/gremlin_platforms.iss, installer/build_installer.ps1, tools/package/*.txt against the tree.
Good news: no path filter names a deleted folder; no step calls a deleted script; every required_files.txt entry maps to something package_native.py builds or copies
(action_plugins/ and theme/ still ship, as QML/JS/SVG only; dill/, vjoy/, vigem/ ship their DLLs; plugins/ exists). The installer ships the whole dist folder, not Python-program files.

| # | File:line | Finding | Verdict |
|---|---|---|---|
| 2.1 | .github/workflows/pylint.yml:1-37 | Manual-only (`workflow_dispatch`), `poetry install` of everything (PySide6 etc.), then `pylint ... --exit-zero`: it can never fail, and duplicates ruff + pyright for the Python that stays (test/, tools/). | REMOVE (user's call: it is the only pylint use; ruff/pyright already run in ci.yml) |
| 2.2 | .github/workflows/ci.yml:4-14,44-48 | Header says "stage 1 of the plan", lint baseline over "the program"; branches list `rust-port` ("the Rust port branch, user 2026-12-11"). Port is finished. | REWORD header; drop `rust-port` from `push.branches` once the port branch is merged |
| 2.3 | .github/workflows/ci.yml:70-74 (job `check`: poetry check --lock / poetry sync / pyright+ruff pin step) | Installs the full Poetry set (PySide6, miniaudio, python-osc, zeroconf, pywin32...) for what is now test harness + tools only. Depends on PYDEPS outcome. | KEEP the job, REWORD after PYDEPS lands (comments at 88-94 name the old reasons) |
| 2.4 | .github/workflows/ci.yml:324-326 (comment "Python and Qt allow-lists") and 167-168 | Fine in meaning (embedded Python for scripts). | OK, KEEP |
| 2.5 | installer/gremlin_platforms.iss:277 `(gremlin/ui/system_tray.py)` | Comment names a deleted file. | REWORD to the Rust owner (tray_host.rs) |
| 2.6 | installer/gremlin_platforms.iss:724 `gremlin/axis_names.py AXES'` | Comment names a deleted file (it is among the reference/python files being deleted). | REWORD |
| 2.7 | installer/gremlin_platforms.iss:1485 `gremlin/driver_jobs.py` | Comment names a deleted file (same). | REWORD to the Rust driver_jobs owner |
| 2.8 | installer/gremlin_platforms.iss:1896 `gremlin/device_initialization.py` | Comment names a deleted file. | REWORD |

Decide with 1.5/2.5-2.8: reference/python keeps gremlin/drivers.py, driver_jobs.py, axis_names.py only because test_installer_drivers.py read them (repoint in flight); once that lands these four installer comments are the last readers' pointers.

---------------------------------------------------------------------------------------------------

## Group 3. Docs describing the Python program as current (17)

### 3a. AGENTS.md (580 lines) - largest finding, REWRITE

CLAUDE.md says "For full coding standards, style rules, and patterns, see AGENTS.md", and README.md:41 points contributors to it. Lines 1-466 are the Python program guide; lines 467-580 are the Rust rules and say "These rules mirror the Python ones above" (line 469).

| # | Lines | Finding | Verdict |
|---|---|---|---|
| 3.1 | AGENTS.md:1,49-52 | Title "JoystickGremlin Developer Guide"; "JoystickGremlin is a Python application (PySide6/QML)". | REWORD: Rust/Qt program, Python only for scripts, tests, tools |
| 3.2 | AGENTS.md:26-28 | Change-control commit rule lists `gremlin/`, `joystick_gremlin.py` (neither exists), omits `plugins/`, `theme/`, `vjoy/`. Mirrors test_spec_line.py (see 3.12) and CLAUDE.md line 27-29. | REWORD with the real folder list |
| 3.3 | AGENTS.md:30-47 | "Mandatory: test before you push": "Before every Contents PUT", `ast.parse` Python, `@QmlElement` decorator rule, `poetry run python -c "import <module>"`, PySide6 imports. GitHub-web-sandbox era, none of it applies to Rust. | REMOVE (replace with: cargo fmt/clippy/test, run_tests.py --changed) |
| 3.4 | AGENTS.md:54-142 | Test section: says run_tests.py runs `test/action_interaction`, `test/integration`, `test/unit` (those folders do not exist; FOLDERS in test/run_tests.py:51-62 = unit, behaviour, parity_ui, qml); names `test/vjoy_guard.py` and `--real-vjoy` (file and flag absent: no match in run_tests.py; test/vjoy_guard.py, test/fake_input.py missing); "all calls to python HAVE TO USE poetry". | REWORD against the current run_tests.py |
| 3.5 | AGENTS.md:143-165 | Lint/pyright commands (`poetry run pyright` now checks only tools/gremlin_mcp), "Running the Application: poetry run python joystick_gremlin.py" (file does not exist). | REWORD (cargo run / installed build) |
| 3.6 | AGENTS.md:167-205 | "Code Structure" lists `gremlin/`, `gremlin/ui/`, `vjoy/` ctypes wrapper, `dill/` "with Python wrapper", `joystick_gremlin.py`; Key Singletons table (gremlin.config, event_handler, mode_manager, ui.backend); Profile Storage `gremlin.profile.Profile`; "Python/QML Bridge". | REMOVE; the Rust crate list at 473-489 already replaces it |
| 3.7 | AGENTS.md:206-322, 348-358 | File headers `# -*- coding`, imports with `from PySide6 import`, type annotations/ANN, naming, Qt patterns (`@QtCore.Signal`, `@QtQml.QmlElement`), error handling `gremlin.error`, logging `logging.getLogger("system")`, singleton metaclass, QML integration. Qt/QML naming bullets (lines 262-265: QML variable and `_id` rules) are still valid for qml/. | REMOVE Python parts; KEEP/move the QML naming rules |
| 3.8 | AGENTS.md:323-346 | "Threads, Waits and Timing": `gremlin.threads`, `gremlin.clock`, `gremlin/error_report.py`, `gremlin/watchdog.py`. Duplicated by the Rust section "Threads, waits and time" (518-533). | REMOVE (Rust version stays) |
| 3.9 | AGENTS.md:360-384 | "Action Plugins": `AbstractActionData`, `AbstractFunctor`, `ActionModel` Python example. action_plugins/ now holds QML only. Also action_plugins/AGENTS.md:1-30 describes `model.py`, `__init__.py`, `gremlin.plugin_manager`, `gremlin.ui.action_models` (files that no longer exist). | REMOVE both; replace with a 3-line "action_plugins/ = editor QML; the action code is native/crates/actions" |
| 3.10 | AGENTS.md:386-440 | Testing conventions: `jgbot` fixture in test/action_interaction/conftest.py, `get_fake_device_guid` example, `gremlin.ui.ui_scale_option.active_scale`, `gremlin.ui.type_aliases`. "Known issues: Pylance PySide6" (447-450). | REWORD/REMOVE (test harness facts that remain: offscreen colon trap, QT_QPA_FONTDIR) |
| 3.11 | AGENTS.md:452-465, 469, 497-499, 543, 568-575 | Pre-commit checks (`import gremlin.ui.live_input`); Rust section "mirror the Python ones above", "keep the Python name", "as `gremlin/input_thread.py` does today", "one variant per old Python subclass", Qt-bridge "integer that crosses to Python ... PySide6 loads first ... os.add_dll_directory" (cxx-qt spike text for the retired PyO3 module setup). | REWORD: the Rust rules must stand alone |

### 3b. CLAUDE.md (user's rules file - ask before changing; report only)

| # | Lines | Finding |
|---|---|---|
| 3.12 | .claude/CLAUDE.md:27-29 | Rule 5 spec-line folder list names `gremlin/`, `joystick_gremlin.py`, `input_tester.py` (none exist; `action_plugins/`, `dill/`, `vigem/`, `vjoy/`, `theme/` are now data/QML/DLL folders only). Mirrored by test/unit/test_spec_line.py:21-33 (`_PROGRAM`, `_PROGRAM_FILES`) and AGENTS.md:26-27. Change all three together. |
| 3.13 | .claude/CLAUDE.md:40, 178-181 | Mentions `tools/pyright_baseline.py` and run_tests.py in the quick-test rule: still right. Nothing to change. |

### 3c. Other working docs and top-level text

| # | File:line | Finding | Verdict |
|---|---|---|---|
| 3.14 | .claude/commands/analyze-component.md (205 lines; lines 2,10,22,34,48...) and .claude/commands/gremlin-code-review.md (166 lines; lines 3-9) | Slash commands written for "Python/PySide6+QML codebase" and "PySide6, QML, and Python code". Also .claude/skills/py-modernize (Python program modernisation) - still usable for tests/tools only. User's .claude config: ask first. | REWORD or REMOVE (user decides) |
| 3.15 | README.md:11,23,29,47-49 | Checked: already correct (native Windows program, Python only for scripts, Rust/Qt/Python-for-packaging build steps). | OK, KEEP |
| 3.16 | RELEASING.md:3 (step 1) "Change it in `version.json` and in `pyproject.toml` so they match." | pyproject `version = "2.0.7"` is a Poetry leftover (`package-mode = false`); no test or tool reads it (grep of test/ tools/ native/ .github/ found none). native/Cargo.toml workspace version is 0.0.0. | REMOVE the pyproject step with the pyproject metadata (see 4.5) |
| 3.17 | claude/plans/README.md:10-26,69 etc. | Index rows still say "Plan ... (not approved to build)" / "not decided" for rust-port.md, rust-port-packaging.md, rust-port-stage-j.md, rust-port-packaging-check.md ("package script still builds the .pyd"); finished port, statuses stale. claude/README.md:62-ish `reference/python/` row (being deleted: MAPFIX/PYDEPS). claude/audits/README.md: index of history, fine. | REWORD statuses to "done/superseded" (history rows are fine to keep); drop the reference/python row when the folder goes |

Also checked and OK: claude/glossary.md (no Python-program text), release-notes/DRAFT-next.md (empty template: header + "What's new in (next version)" only; nothing stale),
claude/README.md (otherwise matches the tree; `grok_rules` row only covers grok_rules.md, see 5.2).

### Help text (qml/help/*.js)
Only mentions of Python: options_profile.js:411,415,459 - they are about user Scripts (.py files the Rust program runs), correct. No Help text describes the Python program or Python-only features. OK.

gh_page (the Jekyll manual, deployed by hand): gh_page/technical/qml_notes.md (lines 10,25-179,341-343,379-389,443-473) is a developer note on "QML and Python": PySide6 slots/properties, `gremlin.ui.backend`, `pyside6-rcc`, "PyInstaller Considerations", "create a development environment ... poetry". All describes the retired program. REMOVE (and the link from gh_page/technical.md). Rest of gh_page is the upstream user manual (README.md:37 says so); not touched.

---------------------------------------------------------------------------------------------------

## Group 4. Config leftovers (7)

| # | File:line | Finding | Verdict |
|---|---|---|---|
| 4.1 | pyproject.toml:50 (`[tool.ruff] extend-exclude`) | Names `gremlin/user_scripts/` (folder does not exist), `resources.py` (generated PySide6 file, see 5.1), `reference/python` (being deleted), `doc` (Sphinx sources, see 5.3). Still needed: `native/crates/scripting/tests/fixtures/`, `test/golden_files/scripts_owner_fixtures/` (both exist), `dist`. | REMOVE the four dead entries as their folders go |
| 4.2 | pyproject.toml:31-34 (`[tool.pytest.ini_options]` pythonpath = [".", "reference/python"], comment about reference/python) | `reference/python` entry and its comment go with the folder; `"."` is still needed if tests import `tools...`/`test...` by path (checked: test_ctl_client and tests use tools/gremlin_mcp through conftest). | REMOVE `reference/python`, REWORD comment (not a dependency edit; PYDEPS owns the rest) |
| 4.3 | pyproject.toml:3-11 (name, version 2.0.7, description "Gremlin-Platforms R1", authors WhiteMagic, license, readme, homepage/repository upstream URLs) | Poetry metadata for a package that is never built (`package-mode = false`). Description says "R1"; homepage/repository point at upstream. | REWORD (minimal valid block) - coordinate with PYDEPS |
| 4.4 | pyproject.toml:48-55 `[tool.ruff]`/`extend-select = ["ANN","I","E501"]` and `per-file-ignores` for claude/audits mockups scripts | ruff runs over the whole repo; fine. | OK, KEEP |
| 4.5 | pyproject.toml `[tool.pyright] include = ["tools/gremlin_mcp"]` | Already limited to the one Python package that stays. | OK, KEEP |
| 4.6 | .qmllint.ini:2 `AdditionalQmlImportPaths=${workspaceFolder}/gremlin/ui;...` | `gremlin/ui` is gone. | REWORD (drop `gremlin/ui`) |
| 4.7 | .gitignore:9,15,19-20,22-24,35 | Entries for output that can no longer occur: `.qt_for_python` (9), `/qml/livedebug/` (15, no code writes it), `/doc/build` and `/doc/api` (19-20, Sphinx), `/releases` (22), `/venv` (23; `/.venv` kept for the Poetry env), line 35 is an orphan comment "The Rust UI module, built by tools/build_ui.py" (script does not exist, nothing follows it). Still valid: `*.pyc`, `__pycache__`, `.pytest_cache`, `/build`, `/dist`, `/installer/drivers/`, `.agent-logs/`, `/gh_page/_site`, `/User_Data/`, `dill_debug*.log` (dill.dll still writes it, the tester reads it), `.jekyll_cache`. | REMOVE the six dead lines |

Other config OK: .gitattributes (golden files, all names exist or are Rust testdata), .git-blame-ignore-revs, .mcp.json (points at tools/gremlin_mcp/server.py, live; hard-coded Poetry venv path is the user's setup).

---------------------------------------------------------------------------------------------------

## Group 5. Other top-level files and folders that served the Python program (7)

Found while checking the top level (outside tools/ and test/). All tracked in git.

| # | Path | Finding | Referenced by | Verdict |
|---|---|---|---|---|
| 5.1 | resources.py (951 KB, generated by pyside6-rcc) | The Python resource module. Rust compiles resources.qrc itself (native/crates/ui/build.rs:210). The J3 prep audit already listed it as "goes with the delete" (item P5). Only references: pyproject.toml:50 (ruff exclude). | none | REMOVE (keep resources.qrc: build.rs:210-211) |
| 5.2 | grok_rules and grok_rules.md (root) | Standing rules from the earlier Grok project, "no longer read" (claude/README.md:66, which lists only grok_rules.md; `grok_rules` has no index row). Duplicate histories. claude/grok-history-handoff.md already preserves them. | claude/README.md:66 text only | REMOVE both (or move to claude/archive/ and list there; user decision) |
| 5.3 | doc/ (56 files: Sphinx conf.py, Makefile, make.bat, source/gremlin/*.rst automodule of `gremlin.*`, source/vjoy/*.rst, r14_intro.md, images) | API docs for the deleted `gremlin` package (`conf.py:7 sys.path.insert(...)`, `autodoc`, `sphinx_autodoc_typehints`); r14_intro.md is upstream R14 text. Nothing builds it (no CI job, not in package lists). | .gitignore:19-20, pyproject ruff exclude | REMOVE the folder, then the .gitignore and ruff lines (4.1, 4.7) |
| 5.4 | tools_osc/ (README.md, PATH_B.md, WIRE.md, osc_listener.py, osc_send_test.py, profile_osc.patch, requirements.txt) | Standalone Path-B OSC tester for the old Python program: README says `python joystick_gremlin.py`; WIRE.md describes edits to gremlin/code_runner.py and joystick_gremlin.py; profile_osc.patch patches `gremlin/profile.py`; requirements pull python-osc and pyvjoy. Open item GL-298 in claude/gap-list.md:462 already says "update or retire". | nothing in tests/CI | REMOVE (tools/osc_send.py is the maintained sender) |
| 5.5 | user_scripts/ (README.md, example.py) | README is upstream's "fork Joystick Gremlin ... setup the dev environment and run Gremlin"; example.py is upstream R14's example (`from gremlin import ...`). Not shipped (package list has no user_scripts), not read by native/. A tested copy already lives at test/fixtures/scripts/upstream_example.py. | none in code | REMOVE, or REWORD into a short "how to write a script" pointer if the user wants a sample in the repo (ask) |
| 5.6 | CHANGELOG.md | Points to GitHub Releases; fine. | | OK, KEEP |
| 5.7 | device_db.json, version.json, resources.qrc, gfx/, dill/, vigem/, vjoy/, plugins/, theme/, qml/, action_plugins/ (QML) | All shipped by tools/package_native.py DATA_DIRS/DATA_FILES and required_files.txt. | package script | OK, KEEP (names `action_plugins/`, `dill/` etc. are historical but live) |

dist/ and `.agent-logs/` are ignored build output; not repo content.

---------------------------------------------------------------------------------------------------

## Summary by verdict

- REMOVE (21): tools/qt_pause_test.py, tools/monitor_keep_off_test.py (+ .log), latency_report `--legacy` (+ its test), .github/workflows/pylint.yml, resources.py, grok_rules, grok_rules.md, doc/ (56 files), tools_osc/ (7 files), user_scripts/ (or reword), gh_page/technical/qml_notes.md, AGENTS.md sections 3.3/3.6/3.8/3.9 (+ action_plugins/AGENTS.md), six .gitignore lines, four dead pyproject exclude/pythonpath entries.
- REWORD (21): AGENTS.md (3.1, 3.2, 3.4, 3.5, 3.7, 3.10, 3.11), RELEASING.md step 1, four .iss comments, fetch_drivers/qt_fetch/package_native docstrings, required_files.txt comment, ci.yml header and branch list, .qmllint.ini, pipe_wire "Rust twin" comments in native/, plans/README statuses, pyproject metadata.
- KEEP: every other tools/ script, tools/package/*.txt, installer scripts/lists (match the tree), README.md, CHANGELOG.md, DRAFT-next.md, claude/glossary.md, Help text, .gitattributes, .mcp.json.
- ASK FIRST (user's files): .claude/CLAUDE.md:27-29 (with test/unit/test_spec_line.py:21-33 and AGENTS.md:26-27), .claude/commands/analyze-component.md and gremlin-code-review.md, .claude/skills/py-modernize.

## Top 10 findings (by weight)

1. AGENTS.md is still the Python program's guide (lines 1-466), contradicts the tree (no gremlin/, joystick_gremlin.py, test/action_interaction, test/integration, vjoy_guard.py, --real-vjoy), and the Rust section leans on "the Python ones above". REWRITE.
2. resources.py (951 KB generated PySide6 module) is tracked and used by nothing. REMOVE.
3. doc/ (56 Sphinx files for the deleted `gremlin` package) builds nowhere. REMOVE.
4. tools_osc/ (7 files, patch against gremlin/profile.py, run instructions for joystick_gremlin.py). REMOVE.
5. Rule 5 spec-line folder list (CLAUDE.md:27-29, AGENTS.md:26-27, test_spec_line.py:21-33) names gremlin/, joystick_gremlin.py, input_tester.py that do not exist. Ask before changing; change the three together.
6. pylint.yml: manual, `--exit-zero`, installs all Poetry deps; can never fail. REMOVE.
7. tools/qt_pause_test.py (PySide6) and tools/monitor_keep_off_test.py(+committed .log): Python-era SSM probes run by nothing; qt_pause_test breaks if PYDEPS drops PySide6.
8. pyproject.toml: ruff excludes for gremlin/user_scripts/, resources.py, reference/python, doc; pytest pythonpath reference/python; stale metadata ("R1", upstream homepage); RELEASING.md step 1 still says to bump pyproject. 
9. installer/gremlin_platforms.iss:277,724,1485,1896 comments name deleted gremlin/*.py files; fetch_drivers.py:12, qt_fetch.py:12, package_native.py:4 docstrings are stale.
10. gh_page/technical/qml_notes.md (PySide6/PyInstaller/poetry developer notes), grok_rules + grok_rules.md, user_scripts/ (upstream dev-setup README), .gitignore dead entries (6), .qmllint.ini `gremlin/ui` path, .claude/commands PySide6 reviews.

No finding here is a blocker for the Rust program: nothing in CI or the installer reads a deleted file.
