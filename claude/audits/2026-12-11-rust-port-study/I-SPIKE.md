# I-SPIKE: stage I packaging spike (embedded Python, flat folder, Qt deploy)

Agent I-SPIKE, 2026-12-11, 17:55 to 18:10 clock. Step 1 of "Order of work" in
`claude/plans/rust-port-packaging.md` (D-RUST-PACKAGING: all option a). Everything ran in a
scratch worktree and the session scratchpad. Nothing was installed and nothing ran as administrator.
The only network use was python.org: one embeddable zip and the release-file API. Qt came from the
existing `C:\Qt\6.11.2` install, so `qt_fetch.py` was not needed.

## Answer: does an embedding exe read `python313._pth`? Yes (verified)

The exe was a spike binary (`pack_spike.exe`, see Files). It is not named python, and it links
`python313.dll` from its own folder. Windows found the `._pth` by the **DLL's** name: the folder
had no `pack_spike._pth`, and CPython's `getpath` checks both the DLL's and the exe's name.
The run used a deliberately hostile environment:
`PYTHONHOME=C:/nonexistent_home PYTHONPATH=C:/nonexistent_pp PATH=C:\Windows\system32;C:\Windows`,
a temporary `USERPROFILE`, and the scratchpad's `tmp_home` as the working folder.

| Run | `sys.flags` | `site` imported | `sys.path` at start | Result |
|---|---|---|---|---|
| `python313._pth` beside the DLL | isolated=1, no_site=1, ignore_environment=1, safe_path=1 | no | `<pkg>\python313.zip`, `<pkg>\DLLs` (exactly the `._pth` lines) | 8 of 8 fixtures load |
| Control: `._pth` deleted | all 0 | yes | `C:\nonexistent_pp`, `<pkg>\python313.zip`, `C:\nonexistent_home\DLLs`, `C:\nonexistent_home\Lib`, `<pkg>` | every fixture fails: `ModuleNotFoundError: No module named 'enum'` |

`sys.prefix` and `sys.base_prefix` are the package folder. `sys.executable` is the exe. No
`PyConfig` fallback is needed, so the scripting crate keeps `#![deny(unsafe_code)]` with no init
code. The control run shows that the `._pth` is what isolates Python. Without it, `PYTHONHOME`
and `PYTHONPATH` leak in, so the manifest check must require the file (plan section 5).

## Finding: the embeddable package's own layout loses every `.pyd` (verified)

As shipped, the embeddable zip puts the `.pyd` files beside `python313.dll`, and its `._pth`
lists `python313.zip` and `.`. The scripting crate's `ISOLATE_SRC` (`native/crates/scripting/src/lib.rs`
58-69) keeps only three entries:
- `dirname(os.__file__)` (here that is the zip);
- `<base_prefix>\DLLs`;
- `<base_prefix>\python313.zip`.

So it drops `.`, the exe's own folder. In that layout (`pkg_full`), after start-up:
`unicodedata`, `_decimal`, `select`, `_socket`, `_ctypes` and `_hashlib` all fail with
`ModuleNotFoundError`. This means `decimal`, `ctypes`, `uuid`'s C part, `zoneinfo` and the others lose their C modules.

The fix needs no code change. Move the `.pyd` files and their DLLs (`libffi-8.dll` and the others)
into `DLLs\`, and write the `._pth` as `python313.zip` + `DLLs`. That layout is what the crate's
header (lib.rs 20-27) already describes. It keeps every `.pyd` importable, with both
`sys.path` entries surviving `isolate_sys_path` (run `pkg_dlls`, all six imports ok). The `.pyd`
dependency DLLs load from `DLLs\` because Python loads extensions with the DLL-load-dir search.

`tools/package_native.py` builds this layout. The alternative would be to add `base_prefix` to
`_keep` in `ISOLATE_SRC`. That is a code change in the scripting crate and was not done; it
would also put the exe folder on `sys.path`, which the `DLLs\` layout avoids.

## The download (decision 4a)

- The Python that PyO3 builds against: the Poetry venv's base,
  `C:\Users\Stacie\AppData\Local\Programs\Python\Python313\python.exe`, version 3.13.15
  (`3.13.15 (tags/v3.13.15:4061bc4, Aug 5 2026) [MSC v.1944 64 bit]`). CI uses
  `PYO3_PYTHON=$(python -c 'import sys; print(sys.executable)')` (ci.yml 204).
- `https://www.python.org/ftp/python/3.13.15/python-3.13.15-embed-amd64.zip`: size
  11,009,825 bytes. SHA-256 `d1f04d990aee1253d8569e8e5104e30fa9f5fa830899f14843448872d936a2cf`.
  This matches python.org's published `sha256_sum` and `filesize` from
  `https://www.python.org/api/v2/downloads/release_file/?release=1117` ("Windows embeddable
  package (64-bit)"); python.org no longer fills `md5_sum`. It was downloaded into its own new
  folder and unpacked with `python -I` `zipfile` into a second folder. Nothing ran from either
  folder; files were copied out. **Not verified:** the GPG (`.asc`) and Sigstore (`.sigstore`)
  signatures. That needs `gpg` or `sigstore`, which are not installed, and installing them is not
  allowed. The SHA-256 pin is the same kind of check as `tools/fetch_drivers.py` makes.
- Contents: `python313.dll` (6.14 MB), `python313.zip` (3.83 MB, 541 entries, `.pyc` only),
  17 `.pyd`, `libcrypto-3.dll` (5.24 MB), `libssl-3.dll`, `libffi-8.dll`, `sqlite3.dll`,
  `python.exe`, `pythonw.exe`, `python3.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`, `python.cat`,
  `LICENSE.txt`, and `python313._pth` (`python313.zip`, `.`, `#import site` commented out).

## Allow-list (decision 4a), how it was derived

1. **Floor (verified):** what the host and the fixtures import. Python's `sys.modules` after
   loading the 8 fixtures needs 181 zip entries and no `.pyd` (`pkg_min`). The stdlib imports
   that the host makes itself are `inspect` (lib.rs 189), `uuid` (variables.rs 886), and `enum`
   and `typing` (`stubs/types.py` 8-9). The fixtures import only `gremlin.*`.
2. **Script surface:** `test/golden_files/script_api.json` names only `gremlin.*` modules.
   Its "incidental star-import names" list holds the stdlib names that Python's
   `gremlin.user_script` leaked to `from gremlin.user_script import *`: `copy functools heapq
   importlib inspect logging numbers random string sys threading uuid weakref`. These are added so
   scripts that used them keep working.
3. **Common script modules (my pick, not a contract):** `math time datetime json collections
   itertools dataclasses enum typing bisect statistics fractions decimal struct queue traceback
   warnings textwrap pprint re os sys pathlib operator contextlib abc array cmath colorsys csv
   base64 hashlib zoneinfo unicodedata winsound ctypes`.

A probe script (scratchpad `spike_scripts/allow_probe.py`) imports roots 1 to 3. Its measured
closure is 66 zip top-level names. The draft adds 3 lazy imports of `datetime.strptime`:
`_strptime`, `calendar` and `locale`. The draft's `STDLIB_ALLOW` holds these 69 names. It also
keeps 7 `.pyd`: `_ctypes` (+ `libffi-8.dll`), `_decimal`, `_queue`, `_uuid`, `_zoneinfo`,
`unicodedata`, `winsound`.

`_hashlib` and its `libcrypto-3.dll` (5.24 MB) are left out. `hashlib.sha256`, `md5` and
`blake2b` still work, from the hash modules built into `python313.dll`
(verified: `spike_scripts/hash_probe.py` loads in a folder without `_hashlib`). Left out entirely:
sockets/`select`/`ssl`, `sqlite3`, `asyncio`, `multiprocessing`, `xml`/`pyexpat`, `email`,
`http`, `urllib`, `tkinter` (not in the embeddable package anyway), `unittest`, `pydoc`, `pip`.
A script that imports one of these gets `ModuleNotFoundError` (verified for `select` and `_socket`).

## Sizes (measured, MB = 10^6 bytes)

| Folder | Python part | of which `python313.zip` | `DLLs\` | Files |
|---|---|---|---|---|
| Embeddable as downloaded (all 34 files) | 21.34 | 3.83 | (flat) 10.25 | 34 |
| `package_native.py --full-stdlib` (Choice 4b) | **20.21** | 3.83 | 10.25 | 27 |
| `package_native.py` trimmed (Choice 4a, the allow-list above) | **8.71** | 1.25 | 1.32 | 11 |
| Floor only (fixtures, no `.pyd`) | 7.25 | 0.78 | 0 | 8 |

`python313.dll` (6.14 MB) is most of what is left after trimming. The draft never ships `python.exe`,
`pythonw.exe`, `python3.dll`, `vcruntime140*.dll` (setup already installs the VC++ runtime;
**not verified** on a PC without it), `python.cat` or `LICENSE.txt`.
`licenses\python.txt` already exists; whether it covers the bundled `libffi` notice is not checked.

Whole draft folder from `tools/package_native.py` (`pkg_native`, Qt deployed but not trimmed): **100.7 MB, 1,835 files**.
- Qt: 78.6 MB. That is 38 `Qt6*.dll` in the root (64.3 MB), `qt\plugins` (3.6 MB) and `qt\qml` (10.7 MB).
- Python: 8.71 MB.
- Rust: 6.8 MB (`gremlin_platforms.exe` 2.0, `gremlin_ui.dll` 3.4, `Gremlin Device Helper.exe` 0.8, `gremlin-ctl.exe` 0.5).
- Data, drivers and licences: 6.6 MB.

The longest relative path is 113 characters (a `qt\qml\QtQuick\Controls\FluentWinUI3\...` image).
For comparison, today's PyInstaller folder is 176 MB (RP-BUILD #13, not remeasured). The Qt figure
is before any trim. windeployqt deploys all five Quick Controls styles (Basic, Fusion, Imagine,
Material, Universal), `Qt6Widgets`, `Qt6OpenGL*`, `Qt6Network`, `tls` and `qmltooling`. These are the trim candidates for Choice 5a's allow-list.

## Start time (measured, release build, warm disk cache)

12 runs each (2 warm-ups dropped). Wall time is for the whole process: start Python, load
`vars_and_io.py` and exit. "Init + first load" is measured inside the exe with core's `SystemClock`.

| Folder | Process wall median (min to max) | Init + first load median |
|---|---|---|
| full stdlib (`pkg_dlls`) | 54.5 ms (52.8 to 58.5) | 30.3 ms |
| trimmed (`pkg_trim`) | 49.9 ms (48.9 to 51.9) | 28.9 ms |
| floor (`pkg_min`) | 41.7 ms (40.2 to 45.1) | 28.9 ms |

`Py_Initialize` plus the start-up probe takes 7 to 15 ms. Later script loads take 0.4 to 0.8 ms
each. The allow-list probe script (about 40 stdlib imports) loads in 61 to 93 ms. Trimming barely
changes the start time; its gain is size.

## Qt deploy (Choice 5a), what was tried

- `windeployqt.exe` exists at `C:\Qt\6.11.2\msvc2022_64\bin` (version 6.11.2).
- On `gremlin_app.exe` it says "does not seem to be a Qt executable" (verified). Today
  `gremlin_app` does not link Qt (`native/crates/app/Cargo.toml` has no `gremlin_ui`). The only
  Qt-linked artefact is `gremlin_ui.dll` (`cargo build --release -p gremlin_ui --features qt`,
  61 s on a warm target).
- So the draft runs windeployqt on that DLL: `--release --qmldir <repo>\qml --plugindir <out>\qt\plugins
  --qml-deploy-dir <out>\qt\qml --no-translations --no-compiler-runtime --no-system-d3d-compiler
  --no-system-dxc-compiler --no-opengl-sw --no-ffmpeg`. It took 4.8 s with no warnings or errors.
- windeployqt does not write a `qt.conf` for the `qt\` subfolders, so the draft writes
  `[Paths] Plugins = qt/plugins, QmlImports = qt/qml`. **Not verified:** that a Qt-owning exe
  finds its plugins and QML through that `qt.conf`. No Rust exe owns a window yet, so this waits
  for gremlin_app to link Qt (phase 2).
- **Not verified either:** the loaded-module check (no second `Qt6Core.dll`), for the same reason.

## `tools/package_native.py` (draft, not wired into CI)

It runs the steps of the plan's section 2:
1. `cargo build --release --locked --workspace`, then `-p gremlin_ui --features qt`, with QMAKE
   taken from `--qt-dir`.
2. Copy the exes under their installed names. `gremlin_app.exe` becomes `gremlin_platforms.exe`;
   `gremlin_device_helper.exe` becomes `Gremlin Device Helper.exe`; `gremlin-ctl.exe` keeps its name.
3. Run windeployqt, plus `--fetch-qt`, which runs `qt_fetch.py` when Qt is missing. Write `qt.conf`.
4. Copy `gfx`, `qml`, `theme`, `licenses`, `release-notes`, `device_db.json` and `version.json`.
   Copy the driver DLLs only in their subfolders (`dill\`, `vjoy\`, `vigem\`; no root copies).
   Copy `native/licenses/*.txt` to `licenses\rust\`.
5. Fetch the pinned embeddable zip, or take `--python-zip`. Check its size and SHA-256 against the
   `PythonPin`, the same way as `fetch_drivers.py`'s `Pin`: download to `.part`, rename only on a match.
   Unpack it to `python313.dll`, the trimmed `python313.zip`, the `DLLs\` allow-list and the `._pth`.
6. Write `program-files.txt` (58 top-level names in the trial) and check the folder against `REQUIRED`.

Trial: `--skip-cargo --release-dir <spike target> --python-zip <download>` took 1.9 s. Then the
spike exe, copied into that folder, loaded 8 of 8 fixtures and the allow-list probe.
`ruff check`, `ruff format --check` and `pyright` are clean.

Open points for review:
- The allow-lists live in the script. The plan wants a committed allow-list file and a guard test.
- The Qt trim allow-list is a TODO.
- There is no manifest test yet (`test_package_manifest.py`).
- The Input Tester is not listed (it has no Rust binary yet).
- `.pdb` files are not kept as a CI artefact.

## Files

- `tools/package_native.py`: new, the draft.
- `native/crates/scripting/examples/pack_spike.rs`: new spike example. It prints the start-up
  flags and `sys.path`, loads the scripts on its command line through `ScriptHost`, and lists
  `sys.modules`. It is a cargo example, so the program crates do not change. `cargo clippy -p
  gremlin_scripting --all-targets --locked -- -D warnings` and `rustfmt --check` are clean (the
  file allows `print_stdout`, `unwrap_used` and `expect_used`, with a reason). Keep it as the
  smoke probe for the `package` CI job, or delete it.
- `claude/audits/2026-12-11-rust-port-study/I-SPIKE.md`: this file.
- Scratchpad only (not in the repo): the download folder `dl_pyembed\`, `py_embed_unpacked\`,
  the test folders `pkg_full`, `pkg_dlls`, `pkg_nopth`, `pkg_trim`, `pkg_trim_nossl`, `pkg_min`,
  `pkg_qt`, `pkg_native` and `pkg_native_full`, the run logs `spike_*.txt` and `probe_*.txt`, and `spike_scripts\`.

## Verified vs not

Verified:
- `._pth` honoured by the DLL name for an embedding exe, giving isolated mode with `site` off.
- `PYTHONHOME` and `PYTHONPATH` ignored with the `._pth`, and leaking without it.
- The `.pyd` loss in the stock layout, and the `DLLs\` fix.
- Fixtures run from the packaged folder.
- The sizes, the start times and the allow-list closure.
- hashlib works without OpenSSL.
- windeployqt works on `gremlin_ui.dll`.
- The draft packager runs end to end (with `--skip-cargo`).

Not verified:
- The GPG and Sigstore signatures of the zip.
- A run without the VC++ runtime installed.
- Qt loading through the written `qt.conf`, and the loaded-module check (no Qt-owning exe yet).
- A full `package_native.py` run including `cargo build`. Its two cargo commands were run
  separately: workspace release in 15 s and `gremlin_ui` qt in 61 s, both on a warm target.
- Whether `licenses\python.txt` covers everything that the embeddable package's `LICENSE.txt` lists.
