# CI workflow check on fu21-b9 (2026-12-13)

Read-only check by CI-CHECK. Nothing was changed except this report; nothing committed.

- Start: 09:03 (clock). End: 09:05 (clock). Estimate given: 5-10 min (no timing data; rough guess).
- Branch read: fu21-b9, through `git show fu21-b9:<path>` and `git cat-file -e fu21-b9:<path>`.
- Workflows: 4 files in `.github/workflows/`: `ci.yml` (3 jobs: check, rust, package), `gh_pages.yml`, `pylint.yml`, `release-exe.yml`.
- Items marked "not checked" are external (GitHub Actions versions, runner image contents, the python.org and vendor download URLs, GitHub secrets). This check has no network access, so they are not verified here.

## Summary

- Steps checked: about 60 across the 4 workflows.
- Exists on fu21-b9: all repo paths, scripts, test paths, options, cargo packages and features, pyproject groups and the Qt feature names.
- NO items: 2 (one broken trigger in `gh_pages.yml`, one empty glob in `pylint.yml`). Both are listed below with fixes.
- Risks that are not step NOs, listed after the NO list.

---

## 1. `.github/workflows/ci.yml`

Triggers: push to `Gremlin-Platforms` and `rust-port`; pull requests to `Gremlin-Platforms`. Env: `QT_QPA_PLATFORM`, `QT_QPA_FONTDIR`, `GREMLIN_OFFLINE`, `PYTHONUTF8`, `GREMLIN_TEST_STALL_AFTER`, `GREMLIN_TEST_PART_LIMIT`, `GREMLIN_SKIP_RUST`.

### Job `check` (windows-latest, Python 3.13.15)

| Step | What it uses | Exists? | Evidence |
|---|---|---|---|
| Checkout code (`actions/checkout@v6`, fetch-depth 0) | external action | not checked (external) | depth 0 needed by `test_spec_line.py`, which exists |
| Set up Python (`actions/setup-python@v6`, 3.13.15) | external action; version pin | yes (pin) | pin `3.13.15` matches `PYTHON` in `tools/package_native.py` line 70 |
| Install Poetry (`abatilo/actions-poetry@v2`, 2.4.3) | external action | not checked (external) | version written in `poetry.lock` header per the comment |
| Check poetry.lock matches (`poetry check --lock`) | `pyproject.toml`, `poetry.lock` | yes | both on fu21-b9 |
| Install dependencies (`poetry sync --no-interaction`) | `pyproject.toml` groups: main deps and `group.dev` (mcp) | yes | pyproject lines 12-38 |
| Install Rust toolchain (`dtolnay/rust-toolchain@master`, 1.100.1, x86_64-pc-windows-msvc) | external action; `native/rust-toolchain.toml` | yes (version matches) | `channel = "1.100.1"` |
| Cache cargo (`Swatinem/rust-cache@v2`, workspaces `native`) | `native/` folder | yes | `native/Cargo.toml`, `native/Cargo.lock` |
| Install baseline pyright and ruff (`tools/pyright_baseline.py --pins`) | `tools/pyright_baseline.py` with `--pins` | yes | `--pins` option at line 158 |
| Restore the test times (`actions/cache/restore@v4`, path `runner.temp/test-state`) | external action; the test-state folder | not checked (external) | `GREMLIN_TEST_STATE` read by `test/run_tests.py` line 87 |
| Lint (`tools/pyright_baseline.py`) | `tools/pyright_baseline.py`, `tools/pyright_baseline.json` | yes | both on fu21-b9; `[tool.pyright] include = ["gremlin_ctl"]` in pyproject, and `gremlin_ctl/__init__.py` and `gremlin_ctl/client.py` exist |
| Tests in random order (`test/run_tests.py --random-order --parts 3`) | `test/run_tests.py`; `--random-order` (line 551), `--parts` (line 549); folders in `FOLDERS` (line 52); `test/unit` | yes | `test/unit` on fu21-b9; `GREMLIN_TEST_PART_LIMIT` read at line 72; `GREMLIN_SKIP_RUST` read at line 621; `test/test_times.json` exists. Import path: `pythonpath = [".", "reference/python"]` in pyproject, and `reference/python/gremlin` exists (see Risk R1) |
| Keep the test times (`actions/cache/save@v4`) | external action | not checked (external) | |
| Keep the test log (`cp` of `gremlin-test-run.log` from the temp folder) | file written by `test/run_tests.py` | yes | `_LOG = tempfile.gettempdir() / "gremlin-test-run.log"` at line 91 |
| Upload the test log (`actions/upload-artifact@v4`) | external action | not checked (external) | |

### Job `rust` (windows-latest, working-directory `native`)

| Step | What it uses | Exists? | Evidence |
|---|---|---|---|
| Checkout code (`actions/checkout@v6`) | external action | not checked (external) | |
| Set up Python for PyO3 (3.13.15) | external action; pin | yes | pin as above |
| Point PyO3 at that Python (`PYO3_PYTHON`, pwsh) | none (env) | yes | `gremlin_app` depends on `gremlin_scripting`, which uses `pyo3.workspace` (`native/crates/scripting/Cargo.toml` line 15) |
| Install Rust toolchain (1.100.1, rustfmt, clippy) | external action; `native/rust-toolchain.toml` | yes | `components = ["rustfmt", "clippy"]` in the toolchain file |
| Cache cargo (workspaces `native`) | `native/` | yes | |
| Format (`cargo fmt --check`) | `native/rustfmt.toml` | yes | file on fu21-b9 |
| Clippy (`cargo clippy --workspace --all-targets --locked -- -D warnings`) | `native/Cargo.toml` workspace (11 members); `native/clippy.toml`; `native/Cargo.lock` (for `--locked`) | yes | `native/Cargo.toml` members: core, os_win, drivers, actions, scripting, ui, ui_shim, app, ctl, helper, input_tester (all exist under `native/crates/`) |
| Tests (`cargo test --workspace --locked`) | same | yes | |
| Cache Qt (`actions/cache@v4`, path `C:/Qt/6.11.2`) | external action | not checked (external) | |
| Get Qt (`python ../tools/qt_fetch.py --version 6.11.2 --out C:/Qt`) | `tools/qt_fetch.py` (path relative to `native/` resolves to repo `tools/`) | yes | `tools/qt_fetch.py` on fu21-b9 |
| Clippy (Qt UI crates) (`cargo clippy -p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt_base ...`) | packages `gremlin_ui`, `gremlin_ui_shim`; feature `qt_base` on `gremlin_ui` | yes | `native/crates/ui/Cargo.toml` package `gremlin_ui`, feature `qt_base`; `native/crates/ui_shim/Cargo.toml` package `gremlin_ui_shim` |
| Clippy (the program with Qt) (`cargo clippy -p gremlin_app -p gremlin_input_tester --features gremlin_app/qt,gremlin_input_tester/qt ...`) | packages `gremlin_app`, `gremlin_input_tester`; features `qt` on both | yes | `native/crates/app/Cargo.toml` package `gremlin_app`, feature `qt`; `native/crates/input_tester/Cargo.toml` package `gremlin_input_tester`, feature `qt` |
| Tests (Qt UI crates) (`PATH=/c/Qt/6.11.2/msvc2022_64/bin ... cargo test -p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt_base --locked`) | same as above | yes | Qt install path follows `tools/qt_fetch.py` output |
| Install cargo-deny (`taiki-e/install-action@v2`) | external action | not checked (external) | |
| Licences, advisories and sources (`cargo deny --all-features check licenses advisories bans sources`) | `native/deny.toml` | yes | file on fu21-b9; no `pyext` or `pyo3` references in it |

### Job `package` (windows-latest)

| Step | What it uses | Exists? | Evidence |
|---|---|---|---|
| Checkout code, Set up Python 3.13, PYO3_PYTHON, Install Rust toolchain, Cache cargo, Cache Qt | as in `rust` | yes / not checked (external) | as above |
| Get Qt (`python tools/qt_fetch.py --version 6.11.2 --out C:/Qt`) | `tools/qt_fetch.py` | yes | |
| Build the program folder (`python tools/package_native.py --out build/package --pdb-dir build/pdb`) | `tools/package_native.py`; options `--out` and `--pdb-dir` | yes | both options in the parser (lines 578-604); builds `gremlin_app`, `gremlin_input_tester`, `gremlin_helper`, `gremlin_ctl` (`PACKAGES`, line 91); `native/crates/helper` is package `gremlin_helper`, `native/crates/ctl` is package `gremlin_ctl` |
| Check the built folder (`python -m pytest --noconftest test/unit/test_package_manifest.py`, env `GREMLIN_PACKAGE_DIR=build/package`) | `test/unit/test_package_manifest.py`; `tools/package/required_files.txt`, `tools/package/qt_keep.txt` (read by the script) | yes | test file on fu21-b9; `GREMLIN_PACKAGE_DIR` read at line 423; `tools/package/required_files.txt` and `tools/package/qt_keep.txt` both exist |
| Keep the symbols (`actions/upload-artifact@v4`, path `build/pdb/*.pdb`) | `--pdb-dir` output | yes | |

---

## 2. `.github/workflows/gh_pages.yml`

Triggers: push to `[$default-branch]` and manual dispatch. Permissions: pages and id-token write.

| Step | What it uses | Exists? | Evidence |
|---|---|---|---|
| Trigger `branches: [$default-branch]` (line 6) | a literal branch name `$default-branch`; a template placeholder | **NO** | GitHub does not expand `$default-branch`, so pushes never match; only manual dispatch runs it |
| Checkout (`actions/checkout@v6`) | external action | not checked (external) | |
| Setup Ruby (`ruby/setup-ruby@v1`, 3.3, working-directory `./gh_page`) | `gh_page/Gemfile`, `gh_page/Gemfile.lock` | yes | both on fu21-b9 |
| Setup Pages (`actions/configure-pages@v5`) | external action | not checked (external) | |
| Build with Jekyll (`bundle exec jekyll build` in `./gh_page`) | `gh_page/_config.yml` | yes | file on fu21-b9 |
| Upload artifact (`actions/upload-pages-artifact@v4`, path `./gh_page/_site`) | external action; the build output folder | not checked (external) | the folder is created by the build step |
| Deploy (`actions/deploy-pages@v4`) | external action | not checked (external) | |

---

## 3. `.github/workflows/pylint.yml`

Trigger: manual dispatch only. Matrix: Python 3.13, Poetry 2.4.3. Pylint step uses `--exit-zero`, so it never fails the run.

| Step | What it uses | Exists? | Evidence |
|---|---|---|---|
| Checkout (`actions/checkout@v6`), Set up Python, Set up Poetry (`abatilo/actions-poetry@v2`) | external actions | not checked (external) | |
| Local venv config, Install project dependencies (`poetry install`) | `pyproject.toml`, `poetry.lock` | yes | |
| Install pylint (`pip install pylint`) | pip | not checked (pip package) | |
| Pylint: `--init-hook="... sys.path[:0] = ['reference/python', 'test']"` | `reference/python` folder; `test` folder | yes | `reference/python/` holds the frozen copy (265 files) |
| Pylint file list `git ls-files 'test/*.py'` | test files | yes | |
| Pylint file list `git ls-files 'tools/*.py'` | tools scripts | yes | |
| Pylint file list `git ls-files 'gremlin_ctl/*.py'` | `gremlin_ctl/__init__.py`, `gremlin_ctl/client.py` | yes | both present |
| Pylint file list `git ls-files 'native/*.py'` | any Python file under `native/` | **NO** (matches nothing) | `git ls-tree` on `native/` shows no `.py` file; harmless because `git ls-files` just returns nothing for this pattern |

---

## 4. `.github/workflows/release-exe.yml`

Trigger: manual dispatch with input `publish` (default true). Permissions: contents write.

| Step | What it uses | Exists? | Evidence |
|---|---|---|---|
| Checkout, Set up Python 3.13.15, PYO3_PYTHON, Install Rust toolchain (1.100.1), Cache cargo (`native`) | as in `ci.yml` | yes / not checked (external) | |
| Get Qt (`python tools/qt_fetch.py --version 6.11.2 --out C:/Qt`) | `tools/qt_fetch.py` | yes | |
| Record the build versions (`$GITHUB_STEP_SUMMARY`) | none | yes | |
| Read version (`version.json`, field `version`) | `version.json` | yes | `"version": "1.1.3"` |
| Release notes (`python tools/release_body.py 1.1.3 --out release-body.md`) | `tools/release_body.py`; `release-notes/1.1.3.md` | yes | `release-notes/1.1.3.md` exists; first line `## What's new in 1.1.3` matches the heading rule in `release_body.py` line 52 |
| Build the program folder (`python tools/package_native.py --out dist/gremlin_platforms --pdb-dir dist/pdb`) | `tools/package_native.py`, `--out`, `--pdb-dir` | yes | as in `ci.yml` package job |
| Check all four programs were built (`gremlin_platforms.exe`, `Gremlin Input Tester.exe`, `Gremlin Device Helper.exe`, `gremlin-ctl.exe`) | names set by `tools/package_native.py` lines 79-83 | yes | `gremlin_app.exe` maps to `gremlin_platforms.exe`; `gremlin_device_helper.exe` maps to `Gremlin Device Helper.exe` (`native/crates/helper` bin `gremlin_device_helper`); `gremlin-ctl.exe` from `native/crates/ctl` bin `gremlin-ctl`; `gremlin_input_tester.exe` maps to `Gremlin Input Tester.exe` |
| Pack portable zip (`Compress-Archive ... dist\Gremlin-Platforms-R2-<version>.zip`) | none beyond the folder | yes | |
| Fetch the bundled drivers (`python tools/fetch_drivers.py`) | `tools/fetch_drivers.py`; `installer/drivers` target | yes | `DEST` = `installer/drivers`; `PINS` has vJoy, ViGEmBus, HidHide and VC_redist, each with a SHA-256 (the VC_redist pin's hash was not re-read in full, see the not-checked list) |
| Build installer (`installer\build_installer.ps1`) | `installer/build_installer.ps1`; `installer/gremlin_platforms.iss`; `tools/package/required_files.txt`; `version.json`; Inno Setup 6 (`ISCC.exe`) on the runner | yes for repo files; Inno Setup **not checked** (runner image) | the script reads `version.json` and `tools/package/required_files.txt`; the `.iss` sources `..\licenses\*` (repo-root `licenses/` exists), `drivers\` files and `..\dist` |
| Scan the build with Windows Defender (`MpCmdRun.exe`) | Windows Defender on the runner | not checked (runner image) | |
| Keep the symbols (`actions/upload-artifact@v4`, `dist/pdb/*.pdb`) | external action; `--pdb-dir` output | yes / not checked (external) | |
| Keep build files (`actions/upload-artifact@v4`) | external action; `dist/...Setup.exe` and `.zip` | yes / not checked (external) | |
| Create GitHub Release (`softprops/action-gh-release@v3`, `body_path: release-body.md`) | external action; `release-body.md` (made by the release notes step) | not checked (external) | |

---

## NO items, with suggested fixes (suggestions only, nothing changed)

1. **`.github/workflows/gh_pages.yml` line 6: `branches: [$default-branch]`.** This is a template placeholder, not a real branch name, so pushes never trigger the Pages deploy (manual dispatch still works).
   Suggested fix: `branches: ["Gremlin-Platforms"]` (the repo's default branch per the git status snapshot), or the actual default branch name at release time.

2. **`.github/workflows/pylint.yml`: the `native/*.py` pattern in `git ls-files`.** Nothing under `native/` is Python on fu21-b9, so the pattern matches no files. It is harmless, because the run uses `--exit-zero` and `git ls-files` just prints nothing for it.
   Suggested fix: remove `'native/*.py'` from the `git ls-files` list (tidy-up, not a failure).

---

## Risks found while checking (not step NOs, but they affect the same run)

- **R1. `test/unit` imports the deleted Python program.** 64 files in `test/unit/` and `test/conftest.py` (plus the `test/behaviour`, `test/fixtures`, `test/golden_files`, `test/program_gate.py`, `test/fake_input.py` files) do `import gremlin...`. The `Tests in random order` step will import these through `pythonpath = ["reference/python"]` in pyproject, so the tests run against the frozen copy in `reference/python/gremlin`, not the program. If `reference/python` is removed, the whole unit part fails at collection. Worth deciding before the end-of-port run (the frozen copy and these tests should go together).
- **R2. `gremlin_ctl` Python still exists on fu21-b9** (`gremlin_ctl/__init__.py`, `gremlin_ctl/client.py`). The pyright `include` in pyproject, the pylint glob and `test/unit/test_gremlin_ctl_client.py` depend on it. If it is deleted, update the pyright include and the pylint glob in the same change.
- **R3. Stale comment in `ci.yml`.** The `rust` job comment says "No Qt step yet", but that job has Qt steps. Documentation only.
- **R4. Dependencies still in pyproject** (PySide6, pywin32, miniaudio, jsonschema, python-osc, zeroconf). `poetry sync` installs them; they are needed by the unit tests that still import the old program. They should go when R1 is resolved.

## Not checked (external; no network in this check)

- All third-party action versions (`actions/*`, `abatilo/actions-poetry@v2`, `dtolnay/rust-toolchain@master`, `Swatinem/rust-cache@v2`, `ruby/setup-ruby@v1`, `softprops/action-gh-release@v3`, `taiki-e/install-action@v2`) and whether they still exist.
- Runner image contents: Inno Setup 6, Windows Defender `MpCmdRun.exe`, the Visual Studio and Qt tooling.
- Download URLs: python.org embeddable zip (`tools/package_native.py`), Qt (`tools/qt_fetch.py`), driver and runtime downloads (`tools/fetch_drivers.py`). The vcredist SHA-256 pin was only partly read.
- GitHub secrets used by `release-exe.yml` (`secrets.GITHUB_TOKEN` is built in).
