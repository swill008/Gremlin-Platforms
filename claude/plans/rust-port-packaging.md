# Rust port, stage I: packaging (decided 2026-12-11: all choices option a)

Written 2026-12-11 by agent I-PLAN (read-only study, 15:42 to 15:44 clock). Decided by the user 2026-12-11
("all approved as recommended"; D-RUST-PACKAGING): every choice below is option a). Since the study, the
Device Helper and gremlin-ctl were built in Rust (manifest through linker arguments in build.rs, no crate), and
CI fetches Qt 6.11.2 with tools/qt_fetch.py (SHA-1 checked) instead of install-qt-action, so Choice 5 a) is
qt_fetch.py plus windeployqt. No code, spec or CI file was changed.
Builds on `claude/plans/rust-port.md` (Progress and decisions), `claude/audits/2026-12-11-rust-port-study/RP-BUILD.md`
(findings 1 to 15), `RP-SPIKE.md` (one process, one set of Qt DLLs) and `claude/program-map/14-native.md`.
Times are "no timing data; rough guess" unless a timings.md row is named.

## 0. What is built today (facts, with lines)

- One PyInstaller recipe, `joystick_gremlin.spec` (473 lines), builds four programs into one folder `dist\gremlin_platforms`
  with one shared `_internal` folder (spec 455-473): `gremlin_platforms.exe` (spec 359-378), `Gremlin Input Tester.exe`
  (spec 294-312, windowed, a separate exe so HidHide can list it, spec 123-125), `Gremlin Device Helper.exe`
  (spec 393-413, standard library only, `uac_admin=True` at spec 412, the only part that runs as administrator),
  and `gremlin-ctl.exe` (spec 434-453, console, standard library only, imports only `gremlin.pipe_wire`).
- Loose data copied beside the program (spec 12-22): `gfx`, `qml`, `theme`, `device_db.json`, `version.json`, `licenses`,
  `release-notes`. Driver DLLs (spec 24-30): `dill.dll` (root and `dill\`), `vJoyInterface.dll` (root and `vjoy\`),
  `ViGEmClient.dll` (`vigem\`). The spec still walks `action_plugins` (spec 5-10) and lists the plugins as hidden
  imports (spec 36-94) although user action plugins were dropped (rust-port.md decision 1): stale on this branch.
- Qt comes from the PySide6 6.11.2 wheel; about 70 Qt DLLs and 25 QML module folders are trimmed (spec 158-261), guarded by
  `test/unit/test_spec_excludes_unused.py`. `packaging/pyi_rth_native_dlls.py` puts the program folder first on `PATH`
  and calls `os.add_dll_directory` (the driver DLLs must be ours, not a copy found on `PATH`; why exactly is unverified).
- Installer: `installer/gremlin_platforms.iss` (3,975 lines). Per-user install, `PrivilegesRequired=lowest` (iss 45),
  `DefaultDirName={autopf}\Gremlin-Platforms` (iss 46), no signing line anywhere (searched the `.iss` and both workflows:
  no `SignTool`, no signing step). `[Files]` copies `{#DistDir}\*` recursively (iss 93), `licenses` (iss 96), three
  driver installers (iss 99-101) and the Visual C++ runtime installer to `{tmp}` only (iss 105; runtime 14.44.35211, iss 28-30).
  The old program is not deleted: `PrepareToInstall` renames `_internal` and `gremlin_platforms.exe` to `.old` and puts
  them back if the install fails (iss 84-87, 390-415, 569-606, 3699-3716); uninstall removes `_internal.old`,
  `gremlin_platforms.exe.old`, `.update-in-progress`, `dill_debug.log`, `drivers\pending.json` (iss 120-127).
  Setup asks the running program to quit through its tray window or its Qt main window class (class names such as
  `Qt6112QWindowIcon`, iss 478-525); `CloseApplications=no` (iss 76).
- `installer/build_installer.ps1` (39 lines) refuses to run unless `dist\gremlin_platforms\gremlin_platforms.exe` and
  `gremlin-ctl.exe` exist (ps1 14-22), checks the four driver installers (ps1 24-32) and calls `ISCC` with a resolved path
  because Qt's deepest files are close to the 260-character limit (ps1 33-36).
- `.github/workflows/release-exe.yml` (116 lines): one `windows-latest` job: Python 3.13, Poetry 2.4.3, `poetry sync`,
  `tools/release_body.py`, `pyinstaller -y --clean joystick_gremlin.spec` (line 63), a check that three exes exist
  (lines 65-76; it does not list `gremlin-ctl.exe`, which `build_installer.ps1` does), a zip, `tools/fetch_drivers.py`,
  `build_installer.ps1`, then the GitHub release. Asset names `Gremlin-Platforms-R2-<version>-Setup.exe` and `.zip`.
- Updater: `gremlin/updater.py`. It finds the Setup asset by name (updater.py 61) and checks size and SHA-256 that GitHub reports
  (`file_matches`, updater.py 322-334), runs `/SILENT /SUPPRESSMSGBOXES /NORESTART /LAUNCH=1 [/LOG=...]`
  (`setup_arguments`, updater.py 337-345), and calls a copy "installed" when `unins*.exe` sits beside the program, "portable"
  when not, "source" when not frozen (`install_kind`, updater.py 308-318). The Qt side is `gremlin/ui/update_model.py`.
- Existing guards: `test_release_installer_names.py` (asset names in the workflow), `test_installer_closes_program.py`,
  `test_installer_drivers.py`, `test_installer_startup.py`, `test_release_notes.py`, `test_spec_hidden_imports.py`,
  `test_spec_excludes_unused.py`, `test_dependency_lock.py` (all in `test/unit/`).
- CI `rust` job (`.github/workflows/ci.yml` 148-205): Python 3.13 for PyO3, Rust 1.100.1, `Swatinem/rust-cache`, fmt, clippy,
  tests, `cargo deny`; the Qt install step is noted as "add when the first cxx-qt code lands" (ci.yml 152-153).
- Scripting crate header (`native/crates/scripting/src/lib.rs` 1-19): packaged program ships `python313.dll`, `python313.zip`,
  `DLLs\*.pyd` and a `python313._pth` beside the DLL; a `._pth` file puts Python in isolated mode.
- Today's sizes (RP-BUILD #13): folder 176 MB, Setup 87 MB. Not remeasured here.

## 1. What the installed folder looks like, by phase

Three phases. Phase 0 is today. Phase 1 is stage H, while PySide6 still owns the process and the window. Phase 2 is after the
switch, when a Rust executable owns the window.

### Choice 1: where the DLLs and data sit in phase 2

Windows looks for a program's DLLs first in the folder of the exe, so a Rust exe that links Qt cannot hide its Qt DLLs in a
subfolder the way PyInstaller's `_internal` does (PyInstaller's bootloader sets the DLL directory for us; a Rust exe has no such
bootloader, and delay-loading every Qt import is not practical with cxx-qt; unverified for cxx-qt).

- a) Recommended: flat. The four exes and all DLLs in the install folder; Qt plugins and QML modules under `qt\` (with a
  `qt.conf` beside the exes naming `qt\plugins` and `qt\qml`); our own `qml\`, `gfx\`, `theme\`, `licenses\`,
  `release-notes\`, `device_db.json`, `version.json` as today; Python under the root as the scripting crate expects.
  The build also writes `program-files.txt` (every file and folder the program owns), and the Inno Setup move-aside and
  uninstall code read that list instead of the two names `_internal` and `gremlin_platforms.exe` (iss 569-606).
  Why: simplest for Windows and for HidHide, which lists exes by path (RP-BUILD #14).
- b) Keep a folder `_internal` for everything but the exes and add a small launcher exe that sets the DLL directory, then
  starts the real program. Keeps today's move-aside code, but adds a fifth exe (more antivirus attention, HidHide would
  list the wrong exe unless the launcher is skipped).
- c) A versioned subfolder per release (`app-1.2.3\`) with a stub at the root. Easiest rollback and update, but moves the
  exe paths on every update, which breaks HidHide's saved exe path, desktop shortcuts and Run-at-startup entries
  (`startup_entry.py`). Not recommended.

### Layout table

| Piece | Phase 0 (today) | Phase 1 (stage H, PySide6 hosts the UI) | Phase 2 (Rust owns the window) |
|---|---|---|---|
| Main exe `gremlin_platforms.exe` | PyInstaller | still PyInstaller (Python process, imports the Rust extension) | `cargo` binary `gremlin_app`, with icon and version resource |
| Input Tester, Device Helper, gremlin-ctl | PyInstaller, share `_internal` | unchanged (Choice 2 below) | Rust binaries (Choice 2) |
| Qt DLLs | PySide6 wheel, trimmed, inside `_internal\PySide6` | same: PySide6's one set; the Rust extension binds to it (RP-SPIKE: one `Qt6Core.dll`) | Qt 6.11.2 SDK, deployed and trimmed beside the exes; PySide6 gone |
| Qt plugins and QML modules | `_internal\PySide6\plugins`, `\qml` | same | `qt\plugins`, `qt\qml` with `qt.conf` |
| Our QML, gfx, theme | `qml\`, `gfx\`, `theme\` (PyInstaller puts them in `_internal` today, spec 13-15) | same | loose folders in the install folder (Choice 3) |
| Python | the frozen interpreter inside the PyInstaller bundle, runs everything | the same interpreter; scripts run in it, no second interpreter | embedded: `python313.dll`, `python313.zip`, `python313._pth`, `DLLs\*.pyd`, only the stdlib scripts need (Choice 4) |
| Python packages | PySide6, pywin32, miniaudio, pythonosc, cffi | PySide6 and what the remaining Python needs; `miniaudio` and `pythonosc` go when the Rust Play Sound and Send OSC land | none (scripts see only the `gremlin` stub package inside the Rust exe, `native/crates/scripting/src/stubs`) |
| The Rust code | none | one extension module (a `.pyd`, built from `native/crates/*` by `cargo` or maturin) inside the bundle, plus the cxx-qt library if separate (RP-SPIKE says "a Rust library", exact form unverified) | linked into the exes |
| Driver DLLs | `dill.dll`, `vJoyInterface.dll`, `ViGEmClient.dll` (spec 24-30) | same; Rust loads them by full path from the install folder | same names; loaded by full path with `libloading`; drop the duplicate root copies (they exist only for `PATH` lookup) |
| Driver installers, licences, release notes | unchanged | unchanged | unchanged; `licenses\` gains one text per Rust crate (`native/licenses/*.txt`, 12 files today) |
| Symbols (`.pdb`) | none | not shipped | built, kept as a CI artefact, never installed (RP-BUILD #15) |

### Choice 3: our QML, loose files or compiled in

- a) Recommended: stay loose files in the install folder (what ships today; the QML screens stay unchanged, rust-port.md
  scope decision; keeps `qml\` editable for debugging and keeps the existing QML guards valid).
- b) Compile the QML into the exe with Qt resources: one file less to lose, a little faster start, but every QML path in the program
  and in `test/` that reads `qml\` as files changes, and a QML typo then needs a rebuild to see.

### Choice 4: which Python the embedded interpreter ships

- a) Recommended: the "embeddable package" layout, trimmed to what scripts import (a stdlib allow-list kept in a file and
  guarded), `site` disabled by the `._pth` file, no `pip`, no `tkinter`, no `idlelib`, no test suite. Scripts that import a third-party
  package stop working; the script API list `test/golden_files/script_api.json` is the contract (rust-port.md decision 4a).
- b) The full standard library, untrimmed: bigger by an unmeasured amount (no data), fewer "module not found" reports from script
  authors.
- c) Keep a Python install outside our folder (the user's): rejected, it breaks isolation and the "no Python needed" goal.

Unverified: that Windows reads `python313._pth` beside `python313.dll` for an embedding exe (the scripting crate header states it;
test it in the first packaging spike). If it does not, the exe can pass the paths through `PyConfig` (needs `unsafe` or PyO3's
config API, and the scripting crate says `#![deny(unsafe_code)]`).

## 2. How each program is built, by phase

### Choice 2: the other three programs after the switch

| Program | Phase 0 and 1 | Phase 2, option a) recommended | Option b) | Option c) |
|---|---|---|---|---|
| Device Helper | PyInstaller, `uac_admin=True` | Rust binary `gremlin_device_helper` (new small crate, no Qt, no Python), manifest `requireAdministrator` embedded by a `build.rs` (a crate such as `embed-manifest` or `winres`, a new dependency that `cargo deny` must pass) | keep it Python in a one-off PyInstaller build (second toolchain in every release) | fold into the main exe as an elevated subcommand: rejected, the whole exe would carry an administrator manifest |
| gremlin-ctl | PyInstaller, console | Rust binary `gremlin_ctl` over `core::wire` and `os_win::pipe::connect` (the same protocol, already tested against Python both ways, `tests/pipe_interop_python.rs`, 14-native.md); `/SUBSYSTEM:CONSOLE` | keep the Python CLI in PyInstaller beside the Rust exes (tiny, but a Python runtime ships only for it) | a Python script run by the embedded interpreter: not a console exe, rejected |
| Input Tester | PyInstaller windowed exe | Rust binary `gremlin_input_tester` using the same Qt deployment and its own `InputTester.qml` | keep PyInstaller (a full second Qt + Python copy just for it; no) | a mode of the main exe: rejected (HidHide needs its own listable exe, spec 123-125) |

Phase 1 changes nothing for these three; PyInstaller still builds all four in one run, and the only addition is the Rust extension
module in the spec's `binaries` (a one-line change in `binaries = [...]`, spec 24-30, and a hidden-import guard row).

Build steps in phase 2 (proposed, one script `tools/package_native.py`, pinned and testable, not a PowerShell blob):
`cargo build --release --locked --workspace` in `native\`, then deploy Qt (Choice 5), then copy data, drivers and licences,
then unpack the pinned embeddable Python (version and SHA-256 recorded the way `tools/fetch_drivers.py` pins the driver
installers), then write `program-files.txt`, then run the manifest check (section 5). `build_installer.ps1` keeps its checks but
lists all four exes.

### Choice 5: how Qt is deployed in phase 2

- a) Recommended: Qt 6.11.2 SDK installed in CI with `jurplel/install-qt-action` (the step ci.yml 152-153 already plans) and
  deployed by `windeployqt` with the program's own QML folders as input, then trimmed by an allow-list file that replaces
  spec 158-261 and keeps the same guard idea as `test_spec_excludes_unused.py` (no QML file imports a module that is not shipped).
  The pin 6.11.2 matches today's wheel, so the QML already tested keeps working.
- b) Copy the files from the PySide6 6.11.2 wheel (RP-SPIKE: same build, same size and time stamp as the SDK's `Qt6Core.dll`).
  No Qt install in CI, but ties release packaging to a Python wheel after Python is gone from the program; rejected as the
  end state, acceptable as a stage H stop-gap.
- c) A vendored, prebuilt Qt in the repository or release assets: reproducible, but a large binary store. Not recommended.

## 3. Inno Setup, updater, uninstall, signing

Installer script changes (phase 2, option a of Choice 1). The asset names, `AppId`, per-user install, driver pages, silent flags
and the setup mutex stay as they are (RP-BUILD #6).

| Item | Change |
|---|---|
| `[Files]` (iss 93) | unchanged text: the recursive copy of `{#DistDir}\*`; only what `DistDir` holds changes |
| Move-aside (iss 390-415, 569-606, 3699-3716) | read the list in the previous install's `program-files.txt` (and keep a built-in fallback of the old names `_internal` and `gremlin_platforms.exe` for the first switch release only; one-time code, would need an `OT-n` entry per CLAUDE.md, user approval first) and move every listed name to `<name>.old`, restore on failure |
| `[UninstallDelete]` (iss 120-127) | add `*.old` of the listed names; new files are removed by Inno itself because it knows what it installed |
| Quit request (iss 478-525) | the Qt main window class name embeds the Qt version (`Qt6112QWindowIcon` for 6.11.2). The Rust exe uses the same Qt version, so unchanged; a guard test pins the Qt version in the deploy script to the class-name prefix |
| Runtime installer (iss 28-30, 105) | the Visual C++ runtime 14.44.35211 must be at least what the Rust binaries and the SDK's Qt DLLs were built with; add a build check that reads the `Qt6Core.dll` and exe import versions (unverified how, rough idea: compare the MSVC toolset recorded in the DLLs) |
| Python runtime | embedded Python 3.13 needs the same Visual C++ runtime; nothing new to install |
| Version info | the Rust exes carry the version from `version.json` through a resource (a `build.rs` step); `Gremlin Device Helper.exe` also carries the manifest |

Updater (`gremlin/updater.py`, `gremlin/ui/update_model.py`, moves to Rust with the UI backend, stage F/H). What must not
change: the asset name rule (updater.py 61), the size and SHA-256 check, the silent argument list (updater.py 337-345), and
"installed" meaning `unins*.exe` beside the program. `install_kind`'s "source" case (updater.py 311-312) disappears because
Rust has no run-from-source mode (RP-BUILD #5); the Rust test replaces it with a developer-run case ("exe lives in a cargo
`target` folder"). Risk: the first release built by Rust is installed over a Python-built install, so setup must handle both
layouts once (see move-aside above).

Code signing: none today (no signing line found). Options: a) Recommended: say "no signing, same as today", and run a
Defender scan step (section 5). b) Sign the exes and Setup with a certificate (cost, a secret in GitHub, `SignTool` lines in the
`.iss` and a workflow step; Inno Setup supports a `SignTool=` directive). c) Sign only Setup. Decision for the user; a Rust exe
with an embedded interpreter and input hooks may get more SmartScreen/antivirus warnings than a PyInstaller exe (unverified,
RP-BUILD #14).

## 4. CI and release workflow

| Piece | Today | Phase 1 (stage H) | Phase 2 |
|---|---|---|---|
| `release-exe.yml` | Poetry + PyInstaller, one job | add Rust toolchain, Qt SDK install (to build against 6.11.2), `cargo build --release --locked -p gremlin_ui`, then PyInstaller as today | no Poetry for the program; steps: toolchain, Qt install, Python embeddable fetch (pinned, hashed), `tools/package_native.py`, manifest check, zip, `fetch_drivers`, Inno Setup |
| Caching | none for build | `Swatinem/rust-cache` (as the `rust` job already has), Qt install cache | the same, plus keep the Qt install cached by version key |
| `ci.yml` | `check` + `rust` jobs | the `rust` job gains the Qt step noted at ci.yml 152-153; a build-only job that packages without publishing (so a packaging break shows on every PR, not only at release) | the `check` (Python) job shrinks to the script and behaviour tests; a `package` job builds the folder and runs the manifest and smoke checks |
| Build matrix | one job | one job (plus the build-only package job) | one job; no matrix needed (x64 only, `ArchitecturesAllowed=x64compatible`, iss 71) |
| Time and size | PyInstaller step: no timing data in this study | no timing data; rough guess: a cold Rust and cxx-qt compile adds several minutes, cached much less | no timing data; rough guess: roughly the same total as today after caching, larger on a cold cache; size no data (RP-BUILD #13 also had none) |

Add the missing `gremlin-ctl.exe` to the workflow's "all programs were built" check (release-exe.yml 65-76; today only three are
listed), and make the same list the single source for `build_installer.ps1` (ps1 14-22) through the manifest.

## 5. Risks and the checks that catch them

| Risk | Why it matters | Check (existing or proposed) |
|---|---|---|
| DLL search order: a second Qt, or a vJoy `vJoyInterface.dll` found on `PATH` | PyInstaller's runtime hook hides this today (hook prepends our folder to `PATH`, `packaging/pyi_rth_native_dlls.py`); a Rust exe has no hook. RP-SPIKE rule: never a second Qt on the path | in phase 2, call `SetDefaultDllDirectories` with the application and system folders first thing in `main`, load drivers by full path; proposed guard: a smoke test of the built folder lists loaded modules and fails on any `Qt6*.dll` outside the install folder, and on a driver DLL from elsewhere (needs a built exe; runs in the `package` CI job, not in unit tests) |
| Qt version mismatch between the Rust build and the deployed DLLs (phase 1: wheel vs SDK) | RP-SPIKE: same build today (identical `Qt6Core.dll` size and time stamp) but only by luck of the pin | proposed unit test: compare the pinned Qt version in `pyproject.toml`/`poetry.lock` with `rust-toolchain`-side pin file and the install-qt-action version string in the workflows; and a post-build check that `Qt6Core.dll` file version equals the pin |
| Python isolation (`._pth`, `PYTHONHOME`, user site-packages leaking in) | scripts must see only the shipped stdlib | `isolate_sys_path` already resets `sys.path` (scripting `lib.rs`, tests `tests/pythonpath.rs`); proposed: manifest test that `python313._pth` exists, has no `import site` line and lists only relative entries |
| Antivirus false positives (embedded Python plus input hooks plus a new unsigned exe) | the in-app updater runs Setup silently; a block means a failed update | proposed: a Windows Defender scan step in the package job (`MpCmdRun.exe -Scan` on the output folder; unverified it works on the runner); before the first release a manual scan upload by the user; keep the "no signing" decision visible |
| Long paths (Qt SDK and QML module trees) | `build_installer.ps1` already warns (ps1 33-36); per-user installs go under `%LOCALAPPDATA%\Programs` | proposed: the manifest test fails if any packaged path plus the default install prefix is longer than a limit (say 240 characters; number is a guess) |
| Files missing from the folder (a Qt module trimmed too far, a QML import without its DLL) | only shows at run time on a deployed build (RP-BUILD #2) | proposed: `test/unit/test_package_manifest.py` reads a committed `packaging/manifest.txt` (required files and folders), checks it against the `Cargo.toml` binary names, `iss` `{#MyAppExeName}` / `{#HelperExeName}`, the workflow's exe check, `build_installer.ps1`; and the package job checks the built folder against the same manifest; extends `test_release_installer_names.py` |
| Stale `.spec` rules after the switch | `test_spec_hidden_imports.py` and `test_spec_excludes_unused.py` pin PyInstaller rules that stop existing | retire them in the same batch that deletes `joystick_gremlin.spec`; their QML half (no QML imports an unshipped module) moves to the new allow-list test |
| Installer move-aside with a new layout | a failed first switch update could leave a half-installed folder | the existing `test_installer_closes_program.py` pattern (text checks of the `.iss`) extended to the new list reading; plus one live silent-update test on a clean VM (needs the user's approval to install, per no-install rule) |
| Update from an old (Python) install to a Rust install | covered above (one-time layout reader) | `OT-n` entry in `claude/todo.md` and a `# ONE-TIME (OT-n)` comment per CLAUDE.md; only if the user asks for compatibility (unreleased program: option b of the user's rule, not the default) |
| Crash and panic reporting | no Python traceback | panic hook already exists (`core::log::install_panic_hook`); `.pdb` kept as a CI artefact |

Note on legacy compatibility (CLAUDE.md "unreleased program"): the clean design says no reader for old installs at all; the
move-aside fallback of the old names is an offered alternative, not the first choice. Recommended: no fallback unless the user's
second person has an install that must be updated in place (unverified who has one).

## 6. Order of work (proposed, effort labelled)

1. Packaging spike (phase 2 on one machine): embedded Python with `._pth`, Qt deploy, one exe loading both; verify the `._pth` lookup and
   the loaded-module check. No timing data; rough guess one session.
2. Stage H gate: add the Rust extension to the existing spec and the Qt pin check (phase 1). Rough guess: small.
3. The manifest test and `tools/package_native.py` (phase 2), written before the switch. Rough guess: one to two sessions.
4. Rust helper, gremlin-ctl and tester binaries; installer move-aside rewrite; release workflow; delete the spec and its two guards in
   the same batch as the first Rust-owned release. Rough guess: one to two sessions each, tester depends on the UI port.

Open questions for the user: Choice 1 (flat layout), Choice 2 (all three become Rust), Choice 3 (loose QML), Choice 4 (trimmed
embedded Python), Choice 5 (SDK in CI), signing (none), and whether any old install must be updatable in place.

## Progress (W-MAP29, 2026-12-11)

- Step 1, the packaging spike: done (decision 4a; `claude/audits/2026-12-11-rust-port-study/I-SPIKE.md`). An embedding exe reads `python313._pth` beside `python313.dll` (isolated, site off); the layout needs both `python313.zip` and `DLLs` (gap RUST-PKG-PYD-DLLS). Trimmed Python 8.7 MB against 20.2 MB full; start unchanged at about 30 ms. Not verified yet: Qt finding plugins through `qt.conf`, and a PC without the VC++ runtime.
- Step 3, part of it: the allow-lists (`tools/package/python_stdlib.txt`, `qt_keep.txt`, `required_files.txt`), the draft `tools/package_native.py` and the guard tests `test/unit/test_package_lists.py` (8 tests) are done. Qt plugins and QML trimmed 14.3 MB to 4.7 MB; Universal style, Basic, Dialogs.quickimpl and folderlistmodel are kept because QML needs them. Still open: the manifest test (`test/unit/test_package_manifest.py`, not written) that checks the built folder, not only the lists.
- 2026-12-12, step 3: the manifest test (`test/unit/test_package_manifest.py`, 27 tests) and the full `tools/package_native.py` (full layout plus `check_folder`) are written; nothing has been built. The end build must verify: `windeployqt --dir` on the Rust library (`gremlin_ui.pyd`, incl. Qt6Charts.dll), the trim on real output, `qt.conf` plugin lookup, a PC without the VC++ runtime, and `fetch_python`'s download.
- QT-SCXML: `qtscxml` added to `tools/qt_fetch.py` DEFAULT_ADDONS (QtQml.StateMachine for `qml/InputListener.qml`); CI Qt cache key is v2.
- IMG-PLUGINS (2026-12-12, decision D-J3-QT-IMAGEFORMATS): the package ships Qt's extra picture-format plugins `qwebp`, `qtiff`, `qwbmp`, `qicns`, `qtga` in `qt/plugins/imageformats/` so WebP, TIFF, WBMP, ICNS and TGA device pictures read as they did through PySide6. They come from the `qtimageformats` add-on: `tools/qt_fetch.py` DEFAULT_ADDONS gains it and the CI Qt cache key is v3 (a v2 cache has no such add-on). `tools/package/required_files.txt` lists the five DLLs; `deploy_qt` copies any listed `qt/plugins/*.dll` that windeployqt left out (this replaces the qoffscreen-only copy) and fails with a message naming the add-on when the Qt install lacks one. The next real fetch downloads `qtimageformats`; nothing was fetched or built here.
- Step 4, part of it: the Device Helper and gremlin-ctl are already Rust; the Input Tester port is running.
- 2026-12-12, PACKAGING (fu21-packaging, from the DOCS-J3 gap list): done in text and checked by tests, not by a full package run: P1 `package_native.py` builds `gremlin_app --features qt` and the other three exes (no `.pyd`); P2 icon and version resource on all four exes (`native/build_support/resource.rs`, `rc.exe` of the Windows SDK, no new crate); P3 windowed subsystem for the program and the tester (`qt` builds); P4 `SetDefaultDllDirectories` (application folder and System32) first in `main`; items 20, 21, 25 installer move-aside reads `program-files.txt` (no fallback for the old `_internal` layout: not asked for, unreleased), `*.old` removed on uninstall, `build_installer.ps1` checks the manifest; item 23 a PE check that no file is linked by a toolset newer than the bundled runtime 14.44 (reads the linker version in the PE header; verified only on stand-in headers); items 28, 30 the release workflow runs the package script, CI has a `package` job; items 17, 32 `.pdb` kept as artefacts. Still open: the Python embeddable download and the first real windeployqt, `qt.conf` lookup, a PC without the runtime, a silent update on a clean VM, `Inno Setup` wildcard `{app}\*.old` (unverified), items 8, 11, 22, 26, 33, 34, 36.
- 2026-12-12, PACKAGING follow-up (user approved the downloads): the pinned Python 3.13.15 embeddable zip (11,009,825 bytes, SHA-256 d1f04d99...a2cf) was downloaded from python.org into its own folder and matched python.org's published hash; the full `package_native.py` run on the real release build (`--skip-cargo`) passes `check_folder`, folder 113 MB. The bundled Visual C++ runtime is now 14.52.37025.0 (18,863,152 bytes, SHA-256 7aca0477...9835, Authenticode "Valid", Microsoft Corporation), so `dill.dll` (toolset 14.50) is covered and the PE check covers every file again (the driver-folder skip is gone). No installer code for the old PyInstaller layout (user rejected it); the old install is removed by hand.
