# PKG-PREP: packaging prep for the end of the Rust port (read-only)

Written 2026-12-13 by PKG-PREP, 09:47 to about 09:53 clock (no timing data; the brief guessed 10-20 min). Everything read from
branch `fu21-b9` with `git show` / `git grep`; the only live reads were `Test-Path` / `Get-ChildItem` / `--version` on this PC
(Qt folder, Inno Setup, `installer\drivers`, `E:\RustBuild\j3`). Nothing built, installed or run. Sources:
`claude/plans/rust-port-packaging.md`, `claude/plans/rust-port-packaging-check.md`, `claude/plans/rust-port.md` (Progress,
"End of port"), D-J3-GATE-2026-12-13 answer 5 in `claude/decisions.md`, `tools/package_native.py` (640 lines),
`installer/gremlin_platforms.iss`, `installer/build_installer.ps1`, `.github/workflows/release-exe.yml`.

## 1. The four end-build checks (D-J3-GATE-2026-12-13 answer 5; plan "Progress" 2026-12-12, packaging-check headline)

Answer 5 only says "the packaging plan's four end-build checks run on the end-of-port build"; the four are the ones the plan
names as unverified (packaging.md Progress, 2026-12-12 step 3, and packaging-check.md intro). What each runs, on what, and the
pass condition (the exact commands are in section 3):

| # | Check | What runs, on what | Pass condition |
|---|---|---|---|
| 1 | `windeployqt` on the real output (plus the trim on real output) | `package_native.py` `deploy_qt`: `windeployqt --release --dir <out> --qmldir <repo>/qml --plugindir <out>/qt/plugins --qml-deploy-dir <out>/qt/qml ...` on the two built Qt exes (`gremlin_platforms.exe`, `Gremlin Input Tester.exe`), then `trim_qt` against `tools/package/qt_keep.txt`, then `check_folder`. The old wording "on `gremlin_ui.pyd`, incl. Qt6Charts.dll" is stale: after the switch it is the exes (the script already does this). | Script exits 0 ("done: ..."); `check_folder` reports nothing: all of `required_files.txt` present (incl. `Qt6Core/Gui/Widgets/Qml/Quick/Charts.dll`, `qt/plugins/platforms/qoffscreen.dll`, five `imageformats` DLLs), only the plugin folders and QML modules of `qt_keep.txt` left, no second Qt DLL below the root, no installed path of 240 characters or more, no linker toolset newer than the bundled runtime 14.52, both GUI exes subsystem 2 with a `.rsrc` section. Extra by eye: every `import` in `qml/` and `theme/` resolves (the trim is the risk, the program run in check 2 shows it). |
| 2 | `qt.conf` plugin lookup | Run the packaged `gremlin_platforms.exe` (and `Gremlin Input Tester.exe`) from the output folder with `QT_DEBUG_PLUGINS=1`, in a temporary `USERPROFILE`, headless (`GREMLIN_TEST_API=1` test mode, `native/crates/app/src/main.rs` header, spec 13 S32-S37, or `-platform offscreen`, `shell/startup.rs` line 84). `package_native.py` writes `qt.conf` with `Plugins = qt/plugins`, `QmlImports = qt/qml`. | The debug output shows the platform plugin, the imageformats plugins and the QML modules loaded from `<out>\qt\...`, none from `C:\Qt` or elsewhere; the main window's QML loads (no "module ... is not installed", no "Could not load the Qt platform plugin"); the exe stays up and answers `gremlin-ctl`. |
| 3 | A PC without the Visual C++ runtime | A machine or VM with no Visual C++ 2015-2022 x64 runtime: install the built Setup silently, or copy the folder. Setup extracts the bundled `VC_redist.x64.exe` (14.52.37025) to `{tmp}` only when missing (iss `RuntimeBundled`, `RuntimeArgs /install /quiet /norestart`). Not testable on this PC (the runtime is installed). | After the silent install on the clean PC: the runtime is installed by setup, `gremlin_platforms.exe`, `Gremlin Input Tester.exe`, `gremlin-ctl.exe` start; the embedded Python (`python313.dll`, which has no `vcruntime140*.dll` beside it by design) starts a script. Needs the user (VM or Windows Sandbox). |
| 4 | `fetch_python`'s download | `package_native.py fetch_python`: downloads `https://www.python.org/ftp/python/3.13.15/python-3.13.15-embed-amd64.zip` into `build\python-embed` (empty today) when no matching file is cached. | File is 11,009,825 bytes and SHA-256 `d1f04d990aee1253d8569e8e5104e30fa9f5fa830899f14843448872d936a2cf` (the script raises "size or SHA-256 differs from the pin" otherwise). It already matched on 2026-12-12 (plan Progress, follow-up); this reruns it from an empty cache through the script itself. A download: needs the user's yes. |

## 2. Reference audit on `fu21-b9`

Present and consistent (all read from the branch):

- Exes: package names `gremlin_app` (no `[[bin]]`, so `gremlin_app.exe`, feature `qt`), `gremlin_input_tester` (`[[bin]]`, feature `qt`), `gremlin_helper` (`[[bin]] gremlin_device_helper`), `gremlin_ctl` (`[[bin]] gremlin-ctl`) match `package_native.py` `PACKAGES`, `QT_PACKAGES` and `BINARIES`. Installed names: `gremlin_platforms.exe`, `Gremlin Device Helper.exe`, `gremlin-ctl.exe`, `Gremlin Input Tester.exe`. Each of the four crates has a `build.rs`; `native/build_support/resource.rs` exists (icon and version resource).
- `tools/package_native.py`, `tools/package/{required_files,qt_keep,python_stdlib}.txt`, `tools/qt_fetch.py` (addons `qtcharts qtspeech qtshadertools qtscxml qtimageformats`), `tools/fetch_drivers.py`, `tools/release_body.py`, `tools/collect_licences.py`, `native/rust-toolchain.toml` (1.100.1, msvc target), `native/Cargo.lock`.
- Data: `gfx/` (icon.ico, icon.png, icon_active.ico, bootstrap-icons.otf, xbox360_two_panel.jpg ...), `qml/` (229 files, incl. `Main.qml`, `tester/InputTester.qml`), `theme/` (69 files), `licenses/`, `release-notes/1.1.3.md` (matches `version.json` 1.1.3), `device_db.json`, `version.json`, `native/licenses/*.txt` (171 files, copied to `licenses/rust/`). Drivers: `dill/dill.dll`, `vjoy/vJoyInterface.dll`, `vigem/ViGEmClient.dll`.
- Installer: `installer/gremlin_platforms.iss` (source = `{#DistDir}\*`, move-aside by `program-files.txt`, `[UninstallDelete] {app}\*.old`, `OutputBaseFilename=Gremlin-Platforms-R2-{#MyAppVersion}-Setup`, `OutputDir=..\dist`, `PrivilegesRequired=lowest`, no signing, driver page skipped when silent: line 3880) and `installer/build_installer.ps1` (reads `required_files.txt`, checks `program-files.txt`, the four driver installers in `installer\drivers`, finds `ISCC` in three places). `installer/drivers/` on this PC holds all four files (vJoy, ViGEmBus, HidHide, `VC_redist.x64.exe`).
- `.github/workflows/release-exe.yml`: already rewritten (Python 3.13.15, Rust 1.100.1, `qt_fetch.py`, `package_native.py --out dist/gremlin_platforms --pdb-dir dist/pdb`, four-exe check, zip, `fetch_drivers`, `build_installer.ps1`, Defender scan, `.pdb` artefact). No `pyinstaller`, `poetry` or `_internal` in it. `joystick_gremlin.spec` and `packaging/` are gone from the branch.
- Qt on this PC: `C:\Qt\6.11.2\msvc2022_64` has `windeployqt.exe`, `qmake.exe`, `Qt6Charts.dll`, `plugins\platforms\qoffscreen.dll`, `qml\QtCharts`, `qml\QtQml\StateMachine`. Python 3.13.15 and `cargo` are on `PATH`. Inno Setup 6 is at `C:\Users\Stacie\AppData\Local\Programs\Inno Setup 6\ISCC.exe` (the third place `build_installer.ps1` looks). `E:\RustBuild\j3` exists with an older release build (08:31-08:34).

### Missing or stale (ranked)

1. **BLOCKER (a real packaging gap): `action_plugins/` is not packaged.** The program loads the action editors' QML from `<root>\action_plugins\...` at run time: `shell/program.rs` line 270 adds the search path `core_plugins=<root>/action_plugins/` and line 674 passes `plugins_dir: root/action_plugins`; the editors are `file:///core_plugins:<action>/<Name>Action.qml` (ui `action_editor_backend.rs` line 81; test data `testdata/*.json`). `action_plugins/` on `fu21-b9` now holds only 35 non-Python files (the `*Action.qml` editors, `SensitivityGraph.qml`, `Comparator.qml`, `response_curve/grid.svg`, `grid_dark.svg`, `render_helpers.js`, `AGENTS.md`). But `package_native.py` `DATA_DIRS` is `gfx, qml, theme, licenses, release-notes` and `required_files.txt` has no `action_plugins` line, so the folder would be left out and every action editor would fail to load in the installed program. (The old PyInstaller spec did walk `action_plugins`, packaging.md section 0.) Nothing in `test_package_lists.py` / `test_package_manifest.py` / `test_package_pins.py` mentions it (grep found no `action_plugins` in `tools/package`, `package_native.py` or those tests). Fix before the end build: add `action_plugins` to `DATA_DIRS`, `dir action_plugins` (and for example `file action_plugins/chain/ChainAction.qml`) to `required_files.txt`, and a manifest-test case. This is program-packaging code, so it needs a spec line or `Spec: none`, and it must be built before the end build, not found by it. Also check `AGENTS.md` inside the shipped folder (harmless but not needed; `theme/` and `qml/` ship their own too).
2. **The local Qt lacks the `qtimageformats` add-on.** `C:\Qt\6.11.2\msvc2022_64\plugins\imageformats` has only `qgif qico qjpeg qsvg` (+ `d` variants); `qwebp.dll`, `qtiff.dll`, `qwbmp.dll`, `qicns.dll`, `qtga.dll` (required by `required_files.txt`, D-J3-QT-IMAGEFORMATS) are missing. `deploy_qt` then raises "imageformats plugins come from the qtimageformats add-on: --fetch-qt", and `--fetch-qt` only runs `qt_fetch.py` when `windeployqt.exe` is missing (it is not), so it will not fix this. Run `python tools/qt_fetch.py --version 6.11.2 --out C:\Qt` by hand first (a download of the add-on from Qt's mirrors; needs the user's yes). Not checked: whether `qtcharts`, `qtscxml` etc. are all present (Charts and StateMachine are).
3. **Python embeddable zip is not cached.** `build\python-embed` does not exist; the default run downloads it (check 4, needs the user's yes). The folder where the 2026-12-12 download was kept is not recorded in the plan (unverified; `--python-zip <file>` accepts a cached copy and still hash-checks it).
4. **`build_installer.ps1` message and path assumptions** are fine, but it needs `dist\gremlin_platforms` (the script's `--out`), not `E:\RustBuild\j3`; use `--out` under the repo's `dist` or pass the folder: the `.ps1` hard-codes `$root\dist\gremlin_platforms` (no parameter). The checklist therefore packages into `<repo>\dist\gremlin_platforms`.
5. **Stale text (no effect on the build):** `installer/gremlin_platforms.iss` comments name the deleted `gremlin/drivers.py` (lines 20, 28, 101, 166, 675, 690, 717, 1402), `gremlin/ui/drivers_model.py` (717), "Python's json" (1062, 2904): the Rust program owns those tables now; comments should name the Rust owner. `test/unit/test_installer_drivers.py` (line 4, 1108) still compares against the frozen Python `gremlin/drivers.py` (reference copy).
6. **Stale licence texts shipped:** `licenses/` still holds `pyinstaller.txt`, `pytest.txt`, `pytest-qt.txt`, `pywin32.txt`, `jsonschema.txt`, `python.txt`, `fmt.txt`, `spdlog.txt` (PyInstaller, pytest, pywin32 are not in the shipped program any more; `python.txt` is still right for the embedded Python; `fmt`/`spdlog`/`dill`/`qt6`/`vcredist`/`vjoy`/`vigembus`/`hidhide`/`bootstrap-icons` are still true). Harmless, a map-check item for the user.
7. **Leftovers on the branch that are not packaging inputs but mention the old build:** `resources.py` (generated PySide6 file, goes with the hybrid; `resources.qrc` stays, compiled into the ui crate), `pyproject.toml` still has PySide6/poetry (kept on purpose for the frozen copy, D-J3-GATE-2026-12-13-C), `ci.yml` and `pylint.yml` still use Poetry (CI only). `user_scripts/` (README + example.py) is not in `DATA_DIRS` and was not in the old spec either: not shipped before, not required (unverified whether the program reads `<root>\user_scripts`; `grep` found no use in `app/src`).
8. Not checked here: `test/unit/test_release_installer_names.py`, `test_installer_startup.py` against the current `.iss` and workflow (they are Python tests; the lead's pre-build quick tests run them).

## 3. Ready-to-run checklist (PowerShell; do not run before batch 9 builds green and the lead says go)

Rules for every command: wrap as `$env:PYTHONUNBUFFERED=1; <cmd> 2>&1 | python E:\Users\Stacie\Documents\GitHub\Gremlin-Platforms\tools\agent_log.py lead`. No program run without a temporary `USERPROFILE` (the real `Gremlin Platforms` folder stays untouched); vJoy is on this PC and must not be removed or changed. Tests only via `cargo test`, never a test exe by hand. Times: no timing data for these steps; rough guess cargo release build several minutes warm, package script 1-3 min plus downloads.

Step 0, preconditions (read-only)

```powershell
$repo = 'E:\Users\Stacie\Documents\GitHub\Gremlin-Platforms'
git -C $repo status --short; git -C $repo rev-parse --abbrev-ref HEAD   # on the merged branch, the action_plugins fix in
python --version                                                         # must read 3.13.15 (PYO3_PYTHON, the pin)
Test-Path 'C:\Qt\6.11.2\msvc2022_64\plugins\imageformats\qwebp.dll'      # False today: do step 1 first
Test-Path "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"             # True
Get-ChildItem "$repo\installer\drivers" | Select Name,Length             # four files
```

Step 1, add the missing Qt add-on (download; needs the user's yes; also check 1's precondition)

```powershell
python "$repo\tools\qt_fetch.py" --version 6.11.2 --out C:\Qt
Test-Path 'C:\Qt\6.11.2\msvc2022_64\plugins\imageformats\qwebp.dll'     # must be True now
```

Step 2, build the release exes in the warm folder (one build of the four programs; the script does this in step 3 if you do not use `--skip-cargo`, so choose one of the two). Separate build, to keep the exes for the batch folder:

```powershell
$env:CARGO_TARGET_DIR = 'E:\RustBuild\j3'
$env:QMAKE = 'C:\Qt\6.11.2\msvc2022_64\bin\qmake.exe'
$env:PYO3_PYTHON = (Get-Command python).Source
Set-Location "$repo\native"
cargo build --release --locked -p gremlin_app -p gremlin_input_tester -p gremlin_helper -p gremlin_ctl --features "gremlin_app/qt,gremlin_input_tester/qt"
# a later build overwrites these: copy the four exes and their .pdb files into this batch's own folder
$batch = 'E:\RustBuild\batch9-release'; New-Item -ItemType Directory -Force $batch | Out-Null
Copy-Item 'E:\RustBuild\j3\release\*.exe','E:\RustBuild\j3\release\*.pdb' $batch
```

(The command is the same one `package_native.py` `cargo_command()` builds. The exe and pdb names: `gremlin_app`, `gremlin_device_helper`, `gremlin-ctl` / `gremlin_ctl.pdb`, `gremlin_input_tester`.)

Step 3, package (checks 1 and 4 run here; the script fails with a list of problems when a check fails)

```powershell
Set-Location $repo
python tools\package_native.py --out "$repo\dist\gremlin_platforms" --skip-cargo --release-dir E:\RustBuild\j3\release --pdb-dir "$repo\dist\pdb" --python-cache "$repo\build\python-embed"
# the last line must read: package_native: done: ...\dist\gremlin_platforms     (exit code 0)
```

Check 4 happens in this run (empty `build\python-embed`: the script downloads and hash-checks the pin). To see check 1 apart, read the output for the `windeployqt` lines and `package_native: N top-level names in program-files.txt`. A second run with `--skip-qt` is not a check, skip it.

Step 4, structure checks the script does not do (read-only, on `dist\gremlin_platforms`)

```powershell
$d = "$repo\dist\gremlin_platforms"
Get-Content "$d\qt.conf"; Get-Content "$d\python313._pth"; Get-Content "$d\program-files.txt"
Test-Path "$d\action_plugins\chain\ChainAction.qml"                  # must be True (blocker 1)
Get-ChildItem "$d" -Recurse -Filter 'Qt6*.dll' | Where-Object { $_.DirectoryName -ne $d }   # nothing
(Get-ChildItem $d -Recurse -File | Measure-Object Length -Sum).Sum / 1MB   # folder size (plan: 113 MB earlier)
```

Step 5, check 2 (qt.conf plugin lookup), on the packaged folder, off the main screen, temporary profile. Read `native/crates/app/src/main.rs` lines 1-40 first (test-mode switches) and use the control API only after that; the form below is the shape:

```powershell
$tmp = Join-Path $env:TEMP 'pkgcheck-profile'; New-Item -ItemType Directory -Force $tmp | Out-Null
$env:USERPROFILE = $tmp; $env:GREMLIN_TEST_API = '1'; $env:QT_DEBUG_PLUGINS = '1'; $env:QT_QPA_PLATFORM = 'offscreen'
$p = Start-Process "$d\gremlin_platforms.exe" -PassThru -RedirectStandardError "$tmp\qt-debug.txt" -WindowStyle Hidden
Start-Sleep 10; & "$d\gremlin-ctl.exe" --help   # then ping through gremlin-ctl or the gremlin MCP; stop with the program's own Quit/ctl command, not by name
Select-String -Path "$tmp\qt-debug.txt" -Pattern 'plugin|QML|Could not|not installed' | Select -First 40
```

Pass: every loaded plugin path starts with `<d>\qt\plugins`; no "Could not find/load the Qt platform plugin"; no QML "module is not installed". Repeat with `Gremlin Input Tester.exe`. (Never kill by process name; stop the process by the `$p` id you just started, or the program's own quit. Reset `USERPROFILE` and the env vars after.)

Step 6, build the installer

```powershell
Set-Location $repo
.\installer\build_installer.ps1     # finds ISCC under %LOCALAPPDATA%\Programs; output: dist\Gremlin-Platforms-R2-1.1.3-Setup.exe
Get-Item "$repo\dist\Gremlin-Platforms-R2-1.1.3-Setup.exe" | Select Name,Length
```

Step 7, uninstall the old Python version by hand (the lead, per the plan, no installer code for it): run the old install's `unins000.exe` (per-user: look in `%LOCALAPPDATA%\Programs\Gremlin-Platforms\`), user data in `%USERPROFILE%\Gremlin Platforms` stays. Do not touch vJoy.

Step 8, silent install (check 3 is this step on the clean PC; on this PC it only proves the install)

```powershell
& "$repo\dist\Gremlin-Platforms-R2-1.1.3-Setup.exe" /SILENT /SUPPRESSMSGBOXES /NORESTART /LAUNCH=1 /LOG="$env:TEMP\gremlin-setup.log"
# the same switches the in-app updater uses; the drivers page is skipped when silent (iss line 3880), so vJoy is not touched (verify in the log)
Get-ChildItem "$env:LOCALAPPDATA\Programs\Gremlin-Platforms" | Select Name
Select-String "$env:TEMP\gremlin-setup.log" -Pattern 'error|failed|rolled|\.old'
```

Step 9, the live test pass (one pass, one go: D-J3-GATE-2026-12-13 answer 12), then one push and one CI run.

## 4. Open items and risks

- Blocker 1 (`action_plugins` not packaged) must be fixed on the merge before the end build. This is a behaviour-less packaging change but it touches program-file lists, so it needs the `Spec:` line and the map pass.
- The `qtimageformats` Qt add-on and the Python embeddable zip need downloads: the user's yes. The Python pin download was approved on 2026-12-12; the Qt add-on is a new download.
- Check 3 (no Visual C++ runtime) needs a clean PC, VM or Windows Sandbox: only the user can provide one. Without it check 3 stays unverified.
- Version: `version.json` and `pyproject.toml` read 1.1.3, `release-notes/1.1.3.md` exists, so the installer is `Gremlin-Platforms-R2-1.1.3-Setup.exe`. The plan says no release or install without the user's word; a new version number or release notes edit needs the user (CLAUDE.md "Release notes every release", user-gated; not part of a local install test).
- Signing: none (D-RUST-PACKAGING 6a); Defender scan only runs in the workflow. A SmartScreen or antivirus warning on first run of the unsigned Rust exes and Setup is possible (unverified, RP-BUILD #14); the lead may run `MpCmdRun.exe -Scan -ScanType 3 -File <folder> -DisableRemediation` locally after step 6.
- `build_installer.ps1` has a fixed folder (`<repo>\dist\gremlin_platforms`), so the package output must go there, not into `E:\RustBuild`; `dist` is git-ignored.
- Long paths: the script checks 240 characters against `C:\Program Files\Gremlin Platforms\`; the real per-user prefix is `%LOCALAPPDATA%\Programs\Gremlin-Platforms\` (about 50 characters, similar). Inno's `ISCC` is given a resolved path by the script.
- `package_native.py`'s `fetch_python` has no retry; a download failure shows as an exception. `--python-zip` can supply a copy.
- Unverified: that the silent setup log shows no driver action; that the Input Tester and program start with the offscreen platform from the packaged `qt/plugins` only; `{app}\*.old` wildcard in `[UninstallDelete]` (packaging.md Progress lists it as unverified).
- The CI workflow `release-exe.yml` has never run on this build; it runs once at the end of the port with the push (`ci-once-at-the-end`).
