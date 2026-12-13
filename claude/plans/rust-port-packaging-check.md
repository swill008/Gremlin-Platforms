# Rust port, J3 gate: packaging check (plan against what exists)

Written 2026-12-12 by DOCS-J3 (read-only comparison, nothing built or run). Compares `claude/plans/rust-port-packaging.md`
(decided 2026-12-11, D-RUST-PACKAGING, every choice option a) with branch fu21-j3 at 1d170342c. Status words: done,
changed (done differently, how), missing. Line numbers are as read on that commit. Facts not checked by a build are marked
"unverified"; the plan's own end-build checks (windeployqt on the real output, `qt.conf` plugin lookup, a PC without the
Visual C++ runtime, `fetch_python` download) have still not been run.

## Headline

- Most of the plan's tooling exists and is guarded: `tools/package_native.py` (498 lines), its three allow-lists in
  `tools/package/`, `test/unit/test_package_lists.py` (8 tests), `test/unit/test_package_manifest.py` (15 tests), the Defender
  scan step in `release-exe.yml`, the Device Helper and gremlin-ctl as Rust binaries.
- The package script is still shaped for the hybrid: it builds `gremlin_ui` as a Python extension (`gremlin_ui.pyd`) and
  never builds `gremlin_app` with `--features qt`. After the switch the program is `gremlin_app` with feature `qt`, which
  needs no `.pyd`. This is the largest packaging gap (item P1).
- The release workflow, the installer script and `build_installer.ps1` still package the PyInstaller folder
  (`dist\gremlin_platforms`, `_internal`). Nothing runs `package_native.py` in CI.
- The Rust executables have no icon, no version resource and no declared Windows subsystem (items P2, P3).
- The first-thing-in-`main` DLL search order call (`SetDefaultDllDirectories`) is not in the code (item P4).

## Checklist, plan item by item

### Section 0 / 1: layout, binaries, data (Choices 1 to 4)

| # | Plan item | Status | Where / how |
|---|---|---|---|
| 1 | Choice 1a, flat layout: four exes and all DLLs in the install folder, Qt plugins and QML under `qt\`, `qt.conf` | done in the script | `tools/package_native.py` `write_qt_conf` (`Plugins = qt/plugins`, `QmlImports = qt/qml`), `deploy_qt` (`windeployqt --dir <out> --plugindir <out>/qt/plugins --qml-deploy-dir <out>/qt/qml`). Required list: `tools/package/required_files.txt`. Never run on a real build; `qt.conf` plugin lookup unverified. |
| 2 | Main exe is the cargo binary with icon and version resource | changed / missing | Binary is `gremlin_app` (`native/crates/app/Cargo.toml`, no `[[bin]]` rename), renamed to `gremlin_platforms.exe` by `BINARIES` in `package_native.py`. No `build.rs` in `native/crates/app/`, so no icon (`gfx/icon.ico` exists; the spec used it at joystick_gremlin.spec 312, 378, 411, 453) and no version resource from `version.json` (item P2). |
| 3 | Device Helper as Rust binary `gremlin_device_helper` with the administrator manifest from `build.rs` | done | `native/crates/helper/Cargo.toml` `[[bin]] gremlin_device_helper`; `native/crates/helper/build.rs` writes `/MANIFEST:EMBED` and `/MANIFESTUAC:level='requireAdministrator'` through linker arguments (no crate, so no `cargo deny` addition). No icon or version resource (P2). |
| 4 | gremlin-ctl as Rust binary over `core::wire` and `os_win::pipe` | done | `native/crates/ctl` (`[[bin]] gremlin-ctl`); `tests/pipe_interop_python.rs` noted in the plan. Console subsystem is the default, nothing to add. No icon (P2). |
| 5 | Input Tester as Rust binary with its own QML | done (feature `qt`) | `native/crates/input_tester` (`[[bin]] gremlin_input_tester`, feature `qt`, `build.rs` uses `qt_module("Qml")`, `("Gui")`). Packaged as `Gremlin Input Tester.exe` by `BINARIES`. `package_native.py` builds it with `--features qt` (`QT_PACKAGES`). No icon, windowed subsystem not declared (P2, P3). |
| 6 | Qt: SDK 6.11.2, deployed by windeployqt, trimmed by an allow-list (Choice 5a) | changed | The plan said `jurplel/install-qt-action`; it is `tools/qt_fetch.py` (SHA-1 checked, `DEFAULT_ADDONS = qtcharts, qtspeech, qtshadertools, qtscxml, qtimageformats`; the last gives the WebP/TIFF/WBMP/ICNS/TGA picture plugins, D-J3-QT-IMAGEFORMATS, cache key v3) plus windeployqt. `qt_keep.txt` (40 lines) lists 4 plugin folders (`imageformats` also holds five required plugin DLLs in `required_files.txt`) and 21 QML modules; `trim_qt` deletes the rest. `qtspeech` is still fetched although text to speech moved to the `windows` crate (D-RUST-J-CRATES): harmless, but nothing in the packaged lists needs it (unverified whether windeployqt still copies `Qt6TextToSpeech.dll`; it only copies what the deployed targets import). |
| 7 | Qt6Charts required (MERGE-PACK) | done in the lists | `required_files.txt`: `dll Qt6Charts.dll`; `qt_keep.txt`: `qml QtCharts`; `native/crates/ui/build.rs` `.qt_module("Charts")` (the axes chart). `qtcharts` is in `qt_fetch.py` addons and CI Qt cache key v2. |
| 8 | `resources.qrc` compiled into the ui crate (the task brief's statement) | done (verified 2026-12-12, PACK-GUARDS) | **Correction:** the Rust program does use `resources.qrc`: `native/crates/ui/build.rs` line 218 `builder.qrc("../../../resources.qrc")` compiles it into the ui crate (the search above only looked for `qrc`/`rcc` text, not the cxx-qt builder call); `qrc:///BootstrapIcons` is loaded by `qml/Main.qml` 2358 and `qml/ScriptManager.qml` 62 (test `signal_object/tests.rs` loads it); `ui_shim/app.cpp` also loads the loose `gfx/bootstrap-icons.otf` by path. The `icons/physical_joystick` entry has no user. Nothing missing; the hybrid delete must keep `resources.qrc` (delete only `resources.py`). Earlier text: No `qrc` / `rcc` / `Q_INIT_RESOURCE` in `native/crates/*/build.rs`, `*.cpp` or `*.rs` (only `qrc:` URL handling in `device_map/photo_url.rs`). Root `resources.qrc` (gfx `icon_joystick_physical.svg` as `icons/physical_joystick`, `bootstrap-icons.otf` as `BootstrapIcons`) and `resources.py` still exist. `native/crates/ui_shim/src/app.cpp` line 123 reports "Failed to load BootstrapIcons", so the font is loaded there from a file or a resource (not traced). Needs the DOC pass or the packaging agent to confirm how `icons/physical_joystick` and `BootstrapIcons` reach the Rust program, and what `qml/BootstrapIcons.qml`, `qml/Main.qml`, `qml/ScriptManager.qml` rely on (P5). |
| 9 | Choice 3a: our QML stays loose files | done | `DATA_DIRS = gfx, qml, theme, licenses, release-notes` copied by `copy_data`; `required_files.txt` lists the folders. |
| 10 | Choice 4a: trimmed embedded Python (`python313.dll`, `python313.zip`, `python313._pth`, `DLLs\*.pyd`) | done in the script, unbuilt | `fetch_python` (pin 3.13.15, 11,009,825 bytes, SHA-256 in `package_native.py`), `unpack_python`, stdlib allow-list `tools/package/python_stdlib.txt` (97 lines). Spike result recorded in the plan's Progress section (8.7 MB against 20.2 MB). `fetch_python`'s download unverified. |
| 11 | Python version must match what PyO3 builds against | done (PACK-GUARDS, 2026-12-12) | `ci.yml` (3 steps) and `release-exe.yml` now install `3.13.15`, the pin in `package_native.PYTHON`; `test_package_pins.py` fails when they differ. `pylint.yml` keeps its `3.13` matrix (lint only, nothing embedded). Earlier text: The pin is 3.13.15; `ci.yml` and `release-exe.yml` use `actions/setup-python` with `"3.13"` (latest patch, whatever the runner has). The exe links `python313.dll` by name, so a patch difference is harmless for linking, but no test pins the embedded patch to the build Python (unverified whether it matters; the minor version `313` is what the name needs). |
| 12 | `device_db.json`, `version.json` copied | done | `DATA_FILES`; `required_files.txt`. |
| 13 | Release notes folder | done | `release-notes/` in `DATA_DIRS` (latest `1.1.3.md`, `version.json` says 1.1.3); `test_release_notes.py` and `tools/release_body.py` are used by `release-exe.yml`. |
| 14 | Driver DLLs by full path from their folders, no root copies | done | `DRIVER_DLLS = dill/dill.dll, vjoy/vJoyInterface.dll, vigem/ViGEmClient.dll`; `required_files.txt`. Whether the Rust loaders use full paths is the drivers crate's matter (libloading in workspace dependencies); the guard that no other copy is loaded is item P4. |
| 15 | Licences: `licenses\` plus one text per Rust crate | done, count changed; guard added (LICENCE-GUARD, 2026-12-13) | `copy_data` copies `native/licenses/*.txt` into `licenses/rust/`. The plan said 12 files; there are 24 now (base64 to zip, incl. `mdns-sd`, `rodio`, `pyo3`, `cxx-qt*`). Guard: `test/unit/test_native_licences.py` requires `native/licenses/<crate name>.txt` for every third-party crate in `native/Cargo.lock` (205 of 223 lock entries; workspace crates skipped). Texts are collected by `tools/collect_licences.py` (run with `python -I`): it reads each crate's folder in the local cargo registry cache and copies its top-level LICENSE*, LICENCE*, COPYING*, UNLICENSE* and NOTICE* files into `native/licenses/<crate>.txt` (several files under one header line each); existing texts are never overwritten. A crate with no licence file is reused from the standard text already in `native/licenses/` only when its Cargo.toml licence names have one (MIT, Apache-2.0, BSD-3-Clause, ISC, Unlicense). 2026-12-13 run: 131 copied, 5 reused, 24 already there, 45 still missing: 34 crates with no folder in the Windows cache (Linux, macOS, Android and WASI crates such as `alsa`, `objc2*`, `ndk*`, `jni*`, `web-sys`, `wasi`, `winnow`, `toml_edit`), `symphonia*` (10, MPL-2.0 text not present, no licence file in the crate) and `r-efi` (LGPL-2.1 option, no standard text). The guard FAILS on these 45 until their texts are added. `cargo deny` checks licences, not the text files. |
| 16 | `program-files.txt` written by the build | done in the script | `write_program_files`; tested by `test_program_files_lists_every_top_level_name`. |
| 17 | `.pdb` built, kept as CI artefact, never installed | missing | No workflow step uploads `.pdb` files (`release-exe.yml` uploads only Setup and zip when not publishing). D-RUST-J-CRASH relies on them for the minidump (`crash-<time>.dmp`, `native/crates/os_win/src/crash_dump.rs`). |

### Section 2: how each program is built, build steps

| # | Plan item | Status | Where / how |
|---|---|---|---|
| P1 | `tools/package_native.py`: `cargo build --release --locked --workspace`, Qt deploy, copy data, unpack Python, write `program-files.txt`, manifest check | partly done, hybrid-shaped | Steps exist (`cargo_build`, `copy_binaries`, `deploy_qt`, `copy_data`, `unpack_python`, `write_program_files`, `check_folder`, `main`). Still hybrid: `UI_EXTENSION = ("gremlin_ui.dll", "gremlin_ui.pyd")` copies the cdylib as `gremlin_ui.pyd`; `QT_TARGETS` deploys Qt for `gremlin_ui.dll`; `QT_PACKAGES = (gremlin_ui, gremlin_input_tester)` builds those two with `--features qt`; `required_files.txt` demands `dll gremlin_ui.pyd`; `test_package_manifest.py` has a `drop_pyd` damage case. `gremlin_app` is built only by the plain `--workspace` build (no `qt` feature, `native/crates/app/Cargo.toml` `qt = [gremlin_ui_shim, gremlin_ui/qt_base]`). Needed at the switch: build `-p gremlin_app --features qt` (set `QMAKE`), run windeployqt on `gremlin_platforms.exe` and the tester, drop `UI_EXTENSION`, the `.pyd` line and its test case. `gremlin_ui` has `crate-type = ["rlib", "cdylib"]` (`native/crates/ui/Cargo.toml`): the `cdylib` goes with `pyext` (TMP-27), or cargo keeps linking a DLL nothing ships. |
| P1b | Python for the PyO3 build (`PYO3_PYTHON`) | done | `cargo_build` sets `PYO3_PYTHON` to `sys.executable` by default; `scripting` is the only crate with `pyo3` after the switch. |
| 18 | Build script is pinned and testable, not a PowerShell blob | done | Python script plus `test_package_manifest.py` (15 tests) and `test_package_lists.py` (8 tests). The plan's Progress text says 27 tests for the manifest file; the file has 15 test functions (parametrised cases may account for the rest: unverified). |
| 19 | Rust Input Tester ships its own Qt deployment from the same folder | done in the script | `QT_TARGETS` includes `Gremlin Input Tester.exe`; windeployqt `--dir` puts every DLL beside the exes. |

### Section 3: Inno Setup, updater, uninstall, signing

| # | Plan item | Status | Where / how |
|---|---|---|---|
| 20 | Move-aside reads `program-files.txt` instead of `_internal` and `gremlin_platforms.exe` | missing | `installer/gremlin_platforms.iss` still moves `_internal` and `{#MyAppExeName}` aside (iss 86 to 92 comments, 122 to 123 `[UninstallDelete]`, 390 to 415, 569 to 606, 3699 to 3716). `program-files.txt` is written by the script but nothing reads it. The plan's fallback for the old names is a one-time code decision for the user (CLAUDE.md OT-n rule; unreleased program: no fallback unless asked). |
| 21 | `[UninstallDelete]` adds `*.old` of the listed names | missing | iss 122 to 123 list only `_internal.old` and the exe's `.old`. |
| 22 | Quit request uses the Qt window class name `Qt6112QWindowIcon` | done (PACK-GUARDS, 2026-12-12) | The installer code already matches only `Qt...QWindowIcon` (version-free); `test_package_pins.py` derives `Qt6112` from `QT_VERSION` and checks the comment and that the code carries no version. Earlier text: iss 478 comment; the Rust exe uses Qt 6.11.2 as well. The plan's guard "pin the Qt version in the deploy script to the class-name prefix" is missing: `QT_VERSION = "6.11.2"` is in `package_native.py`, `test_installer_closes_program.py` is the only related test (unverified that it compares the two). |
| 23 | Visual C++ runtime installer 14.44.35211 at least what the Rust binaries and Qt DLLs need, with a build check | missing check | iss 28 to 30 (`RuntimeBundled`), 643 (`vc_redist.x64.exe`). No build step compares the toolset recorded in the DLLs. `test_package_manifest.py` asserts the package does not ship the C runtime DLLs itself (`vcruntime140.dll`, `vcruntime140_1.dll` list at about line 203). |
| 24 | Version info in the Rust exes from `version.json` | missing | Only the Device Helper has a manifest; no version resources (P2). |
| 25 | `build_installer.ps1` lists all four exes through the manifest | missing | `installer/build_installer.ps1` checks `gremlin_platforms.exe` and `gremlin-ctl.exe` in `dist\gremlin_platforms` (message "run pyinstaller joystick_gremlin.spec"); the Input Tester and Helper are not checked; it does not read `required_files.txt`. |
| 26 | Updater: asset names, size and SHA-256 check, silent arguments, "installed" = `unins*.exe` beside the program | not part of this check | `gremlin/updater.py` is a Python source until the Rust updater (WinHTTP, D-RUST-J-CRATES) is the one the program uses; the `install_kind` "source" case disappears (plan section 3). Not verified in this pass: that the Rust updater keeps asset name rule, SHA-256 check and the silent argument list. Recommend the packaging agent compares `native/crates/ui/src/update*` against `gremlin/updater.py` 61, 308 to 345. |
| 27 | Code signing: none; Defender scan step | done | `release-exe.yml` step "Scan the build with Windows Defender" (`MpCmdRun.exe -Scan -ScanType 3`, exit 2 stops the release). It scans `dist\gremlin_platforms`, `dist\Gremlin Input Tester` (skipped when absent) and the Setup exe: the paths follow the PyInstaller layout (item 28). |

### Section 4: CI and release workflow

| # | Plan item | Status | Where / how |
|---|---|---|---|
| 28 | `release-exe.yml` after the switch: toolchain, Qt install, Python embeddable fetch, `tools/package_native.py`, manifest check, zip, `fetch_drivers`, Inno Setup | missing | Still Poetry, `poetry sync`, `tools/build_ui.py` (builds `gremlin_ui.pyd`), `pyinstaller -y --clean joystick_gremlin.spec` (line "Build executable"), zip of `dist\gremlin_platforms`. Done in it already: Rust toolchain 1.100.1, Qt fetch, the four-exe check including `gremlin-ctl.exe` (the plan's "add the missing gremlin-ctl.exe" is done), Defender scan, release notes, `fetch_drivers`. |
| 29 | `ci.yml` `rust` job gains the Qt step | done, with a hole | `ci.yml` rust job: Cache Qt (`qt-6.11.2-msvc2022_64-v2`), Get Qt, `cargo clippy -p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt`, `cargo test ... --features gremlin_ui/qt`. Not covered: no step builds, lints or tests `gremlin_app --features qt` or `gremlin_input_tester --features qt` (searched `ci.yml`: the only `gremlin_app` build is `cargo build -p gremlin_app --locked` without `qt`, line 172). The program that ships is therefore never compiled by CI before the release. Part of item P1. |
| 30 | A build-only `package` job in `ci.yml` so a packaging break shows on every PR | missing | No `package` job; `package_native.py` is never run by a workflow. |
| 31 | `check` job shrinks to scripts and behaviour tests after the switch | missing (post-switch work) | `ci.yml` `check` still does `poetry sync`, `build_ui.py`, `import pytest, PySide6`, the Python test run and the parity corpus. Parity corpus builds `gremlin_app` with `PYO3_PYTHON` set to the Poetry Python. The parity corpus runs Python against Rust: it needs the frozen Python reference (`reference/python/`, D-RUST-J-PY-SOURCES) after the switch. |
| 32 | `.pdb` as a CI artefact | missing | See item 17. |

### Section 5: risks and guards

| # | Plan item | Status | Where / how |
|---|---|---|---|
| P4 | `SetDefaultDllDirectories` (application and system folders) first thing in `main`; drivers by full path | missing | No `SetDefaultDllDirectories` or `AddDllDirectory` anywhere in `native/crates` (searched `*.rs`, `*.cpp`). |
| 33 | Smoke test of the built folder: loaded modules, no `Qt6*.dll` outside the install folder, no driver DLL from elsewhere | missing | `check_folder` checks the folder on disk (no second Qt file inside it, per the plan), not the loaded modules of a running exe. |
| 34 | Qt version pin test across `pyproject.toml`, workflows, the package script | done, except pyproject (PACK-GUARDS, 2026-12-12) | `test_package_pins.py` compares `QT_VERSION`, `qt_fetch.py`'s default and calls, both workflows' `--version`, `C:/Qt` and `/c/Qt` paths and the cache key. `pyproject.toml`'s PySide6 pin is left out on purpose: it goes with the hybrid delete. Earlier text: Pins exist in `package_native.py` (`QT_VERSION`), `qt_fetch.py` calls, both workflows (`6.11.2`), and the cache key. `pyproject.toml` still pins `PySide6 >=6.8, <6.12`; that line goes with PySide6 at the switch (hybrid list). No test compares the three Qt pins (unverified). |
| 35 | Python isolation: `python313._pth` has no `import site`, relative entries only | done | `check_folder` and the `bad_pth` / `site_in_pth` damage cases in `test_package_manifest.py`; spike result in the plan Progress. |
| 36 | Long paths check (packaged path plus install prefix under 240 characters) | done (PACK-GUARDS, 2026-12-12) | `check_folder` calls `long_paths`: `C:\Program Files\Gremlin Platforms\` plus the path must stay under 240 characters (`INSTALL_PREFIX`, `MAX_INSTALLED_PATH`); tests in `test_package_manifest.py`, plus one that the repository's own data folders fit. Earlier text: Not found in `package_native.py` function list or the manifest test names; the `.ps1` warning about 260 characters remains. |
| 37 | Stale `.spec` guards retired in the batch that deletes `joystick_gremlin.spec` | open (post-switch work) | `test/unit/test_spec_hidden_imports.py` and `test_spec_excludes_unused.py` still exist. See the delete list (`rust-port-hybrid-delete-list.md`). The QML half of `test_spec_excludes_unused.py` (no QML file imports a module that is not shipped) is already in `test_package_lists.py` (the "every import has a qml line" check named in `qt_keep.txt`). |
| 38 | Installer move-aside guard, live silent-update test on a clean VM | missing | `test_installer_closes_program.py` exists for the old layout. The live test needs the user's approval to install. |
| 39 | Crash and panic reporting | done | `core::log::install_panic_hook`; `os_win/src/crash_dump.rs` writes `crash-<time>.dmp` and a `crash.log` line (D-RUST-J-CRASH). `.pdb` upload is missing (item 17). |

### Extra items found

| # | Item | Status | Detail |
|---|---|---|---|
| P2 | Icon and version resource on the four Rust exes | missing | No `build.rs` in `app`, none sets an icon or `VERSIONINFO` in `ctl`, `input_tester`, `helper` (helper's `build.rs` writes only the manifest). The installer's shortcuts, Explorer, and Windows' "Run at startup" entry show the generic icon; the spec's `icon="gfx\\icon.ico"` had it. |
| P3 | Windows subsystem of `gremlin_app` and the tester | missing | No `windows_subsystem` or `/SUBSYSTEM` anywhere in `native/crates`. Without it the installed program opens a console window (the PyInstaller exe was windowed; the tester spec line says windowed). `gremlin-ctl` stays console. `test_package_manifest.py` does not check the subsystem (unverified: a check would read the PE header). |
| P5 | `resources.qrc` / `resources.py` at the repository root | open question | See item 8. After the switch `resources.py` (a generated PySide6 file, excluded from ruff in `pyproject.toml`) goes; `resources.qrc` goes or moves into the ui crate. |
| P6 | `joystick_gremlin.spec` still lists `action_plugins` and hidden imports | known | The plan noted this as stale; the whole file goes at the switch. |
| P7 | Trailing `Qt6Widgets` / tray | unverified | D-RUST-J-TRAY keeps `Qt6Widgets` (QSystemTrayIcon, QApplication in `ui_shim`); `native/crates/ui_shim/build.rs` links `Widgets`, `PrintSupport`, `Quick`, `Gui`, `Qml`. windeployqt should copy them; `required_files.txt` does not name them (only `Qt6Charts.dll`). The manifest check would not notice a missing `Qt6Widgets.dll`. |

## Counts

45 rows. Roughly: 21 done, 3 changed (2, 6, 15), 16 missing, 5 open or unverified (8, 11, 22, 26, 36). Some rows hold two
findings, so the numbers are approximate; use the tables, not the totals.

## Order that follows from this (proposal only)

1. At the switch, in the same batch as the spec deletion: P1 (script builds `gremlin_app --features qt`, drops the `.pyd`),
   P2, P3, P4, items 20, 21, 25, 28, 30, 31.
2. Before the end build: items 8, 11, 22, 23, 33, 36, P7 (checks that need a built folder or a small test).
3. End build (the user's rule: build, install and test once at the end): the plan's four unverified checks, then a silent
   update on a clean VM with the user's approval.
