# RP-DEPS: libraries and Qt modules the Rust port must replace

Start 09:53, end 09:56 (clock). Read-only study; no code run. Counts come from Grep over `gremlin/`, `action_plugins/`, `vjoy/`, `vigem/`, `dill/`, `gremlin_ctl/`, `joystick_gremlin.py`, `input_tester.py`.

## Verdict

The plan is workable but under-specifies four things: (1) the control API and device-helper pipes speak Python's `multiprocessing.connection` wire protocol, which Rust must reimplement; (2) the Qt surface is wider than "QML plus models" (QtCharts, QtPrintSupport/QPdfWriter, QtTextToSpeech, QtNetwork, QtWidgets, `QPainter` image work, dynamic `qmlRegisterType` of plugin QML types), and cxx-qt binds little of it out of the box; (3) saved-file byte output (profile XML via minidom pretty-print, JSON with Python's default `ensure_ascii`, float `str()`) differs from the obvious Rust crates; (4) `pywin32` (tray, key injection, WMI, window polling) and `miniaudio` have no direct crate with the same behaviour. No third-party dependency is a hard blocker, but the Qt gaps (QtCharts, QtPrintSupport, QtTextToSpeech) and the pipe protocol are major.

## Dependencies (pyproject.toml, program side)

Program dependencies: jsonschema, miniaudio, PySide6 (<6.12), pywin32, python-osc, zeroconf 0.147.0 (PyInstaller, pytest*, ruff, pyright are build/dev; `mcp` is dev-only for `tools/gremlin_mcp/`).

| Library/module | Used for (file:line) | Rust equivalent | Behaviour differences | Risk |
|---|---|---|---|---|
| jsonschema | `gremlin/input_cache.py:129` validates the device database | `jsonschema` crate (mature, Draft 2020-12/7) | Error messages differ (are they shown to users? unverified); schema draft must match | Low |
| miniaudio | `gremlin/audio_player.py:42-52` decode file, raw PCM stream, PlaybackDevice | `miniaudio` crate (bindings, maintained) or `rodio`/`symphonia` | Same C library via bindings: same decode formats. rodio would change formats/latency | Low-medium |
| PySide6 QtCore/QtGui/QtQml/QtQuick | QObject, models, timers, threads, QML types (see Qt table) | `cxx-qt` + `cxx-qt-lib` | Partial binding only (see Qt table) | High |
| pywin32 (win32api/con/gui/process, win32com) | tray icon and menu `gremlin/ui/system_tray.py`; key injection `gremlin/keyboard.py:15`; foreground window `gremlin/process_monitor.py:12-13`; WMI process list `process_monitor.py:126-129` | `windows` crate (Microsoft, very mature); WMI via `wmi` crate or `windows` COM | Tray: `Shell_NotifyIcon` hand-written (also `tray-icon` crate, but we own a custom WNDCLASS today). WMI `Win32_Process` through COM is verbose. `win32con.VK_*` (73 uses) become constants from `windows` | Medium |
| python-osc | `gremlin/osc.py:336-379` server, packet decode; `osc_output.py:47` UDP client | `rosc` (small, maintained) | Type tags and bundle/nested-bundle edge cases, timetags, blob/midi/argument types: verify against `rosc`. Server is `BlockingOSCUDPServer`; Rust writes its own socket loop | Medium |
| zeroconf 0.147.0 (pinned) | `gremlin/osc_discovery.py:36` OSC discovery (mDNS) | `mdns-sd` crate (active, pure Rust) | Different API and timing; pin reason (0.147.0 date) means the Python side was already fragile. Service-record format must match what companions advertise | Medium |
| shiboken6 | `gremlin/gc_guard.py:28,66` `isValid` guard | none needed (no GC of Qt wrappers) | Whole `gc_guard.py` and `gc` work becomes moot; delete, not port | Low |
| PyInstaller | `joystick_gremlin.spec` (two analyses: main + input tester, `datas`, `binaries`, custom filtering at lines 237-245) | `cargo` + installer step; Qt deployment via `windeployqt` | Installer, spec and "QML plugins collected" logic all need replacing; user scripts need an embedded Python runtime shipped | High (not a library but the same plan gap) |
| PyO3 (planned) | embeds Python for user scripts (`gremlin/user_script.py`) | `pyo3` | Needs bundled Python 3.13 + PySide6-free script API. `user_script.py:35` imports PySide6 itself, so scripts today may touch Qt types (unverified which) | High |

## PySide6 modules and classes (cxx-qt coverage)

Module import counts: QtCore (all), QtGui (about 23 files), QtQml (7), QtQuick (4), QtNetwork (1 file, `ui/update_model.py`), QtPrintSupport (1 file, `ui/hardware_profile.py:1054-1076`), QtCharts (`ui/device.py:13,652`), QtWidgets (`joystick_gremlin.py:51,1054`), QtTextToSpeech (`gremlin/tts.py:17`). No QtMultimedia, QtSvg, QtWebEngine.

QML side imports (qml/): QtQuick, QtQuick.Controls (+ Universal style, 56 files), Layouts, Window, Dialogs (7), Shapes (3), Templates (2), Qt.labs.qmlmodels, QtQml.Models, QtQml.StateMachine (1), QtCore (1), QtCharts (1). Eight custom modules (`Gremlin.*`) are registered from Python (`@ta.QmlElement` in 65 files; `QML_IMPORT_NAME` in `gremlin/ui/type_aliases.py:36`).

| Feature | Where | cxx-qt status | What we write |
|---|---|---|---|
| QObject with ~570 `Property` and ~1340 `Slot/Property` decorators, 425 signals | `gremlin/ui/*` | cxx-qt `#[qobject]` supports properties, invokables, signals | Large mechanical rewrite; QVariantMap/QJSValue arguments are the awkward part |
| `QAbstractListModel` subclasses (43 uses) | `ui/*_model.py` | cxx-qt supports `QAbstractListModel` inheritance (documented, but model-reset/inserted APIs need unsafe-ish wrappers) | Per-model boilerplate; moderate |
| `QJSValue` slot args (`ui/backend.py:419-420,765`) | command list/run callbacks | Not bound in cxx-qt-lib (unverified) | C++ shim to call back into JS |
| `qmlRegisterType` at runtime (`gremlin/plugin_manager.py:210`) | action-plugin QML types registered dynamically per plugin folder | cxx-qt registers at compile time via build script; dynamic registration is not the model | Actions are now compiled in, so registration becomes static: fine, but plugin_manager "discovery" semantics disappear; the 29 actions need a static list. Needs a decision |
| `QQmlEngine.setObjectOwnership` (`ui/debug_mode.py:122`) | ownership control | not exposed (unverified) | C++ shim |
| QtCharts `QLineSeries` slot (`ui/device.py:652`, one QML file) | axis chart | Not in cxx-qt-lib | C++ binding written by us, or drop QtCharts for QML `Canvas`/`Shape`. Needs user/spec decision |
| QtPrintSupport `QPrinter`, `QPrintDialog`; `QPdfWriter`, `QPainter` (`ui/hardware_profile.py:1054-1076`, `ui/util.py:728-735`, `ui/device_photo.py:311`, `hardware_profile.py:268,332`) | print/PDF of hardware profile, image diff and compositing | Not bound | C++ shim for a print/PDF path; alternative: Rust `printpdf` changes output look |
| QtTextToSpeech `QTextToSpeech`, `QVoice` (`gremlin/tts.py:17,72`) | spoken feedback | Not bound | C++ shim, or Windows `SAPI` / `Windows.Media.SpeechSynthesis` through the `windows` crate (voice list and rate differ) |
| QtNetwork `QNetworkAccessManager`, `QNetworkReply`, `QSslSocket` workaround (`ui/update_model.py:7-96`) | update checker | Not bound | Replace by `reqwest`/`ureq`; the HTTP/2-off workaround note shows TLS quirks to retest |
| QtWidgets `QApplication` subclass (`joystick_gremlin.py:1054`) | app object; `QPrintDialog` needs it | cxx-qt-lib has `QGuiApplication`, not `QApplication` (unverified) | Choose Gui vs Widgets app; `QPrintDialog` forces Widgets |
| `QAbstractNativeEventFilter` (1 mention) | native events | not bound | C++ shim if really used; also `screen_saver_mode.py` has its own WM_INPUT window |
| `QQuickItem`/`QQuickTextDocument`/`QQuickTextInput`/`QQuickWindow` manipulation (29+22+3 uses) | reach into QML items from Python | cxx-qt-lib exposes few Quick classes | C++ shims; or move logic into QML |
| `QImage`, `QImageReader`, `QBuffer`, `QByteArray` (35, 5, 5, 196 uses) | device photos, hardware diff | cxx-qt-lib has QImage, QByteArray; `QImageReader`, `QBuffer`, `QIODevice` not (unverified) | Use `image` crate for decoding; behaviour (EXIF rotation, formats) may differ from Qt |
| `QProcess`, `QLockFile`, `QStandardPaths`, `QDesktopServices`, `QClipboard`, `QFontDatabase` | scattered | Partly in cxx-qt-lib (`QUrl`, `QString`...), others not | Use Rust std (`std::process`, `fs2`, `dirs`, `open`, `arboard`) rather than binding |
| `QLoggingCategory` (`qt_log.py`) | route Qt messages | message handler needs C++ | small shim |
| `QWindow` (47 uses), `QScreen` (19) | window placement, Screen Saver Mode | partly | shim; placement code is spec'd behaviour |

Key point: "cxx-qt backend" means we also write and maintain a C++ layer for at least: QtCharts, printing/PDF, text-to-speech, QJSValue, ownership, QQuick item reach-ins.

## Heavy stdlib features

| Library/module | Used for (file:line) | Rust equivalent | Behaviour differences | Risk |
|---|---|---|---|---|
| xml.etree (48 files, 40+ action/profile modules) | profile/action XML parse+write `gremlin/profile.py`, `base_classes.py:254,271`, every `action_plugins/*/__init__.py` | `quick-xml` or `roxmltree`+writer, `xmltree` | ET keeps attribute insertion order; escapes `& < >` in text, `& < > "` in attributes, and `\n \t \r` in attributes; empty elements as `<a />` with a space (`ET.tostring`); quick-xml escaping/self-close differ | High |
| xml.dom.minidom (`gremlin/profile.py:24,1787-1788`) | final profile file = `toprettyxml(indent="    ")` of the ET string | none equivalent | minidom output: `<?xml version="1.0" ?>` declaration (note space before `?>`), `<a/>` self-closing without a space, one-text-child elements kept on one line, attributes escaped with `&quot;` and `&amp;`, text with whitespace/newlines gets extra indentation. A byte-exact writer must be hand-written. Matters for History diffs (`history_profile.py` compares XML text) and stored profile hashes | High |
| json | config `config.py:284,367` (`sort_keys=True, indent=4`), many files `indent=2`, `device_library.py:222,528`, `modules/device_zip.py:311-326` (default `ensure_ascii=True`), history JSON lines (`ensure_ascii=False`) | `serde_json` (+ `preserve_order` feature) | (a) default Python escapes non-ASCII to `\uXXXX`, serde_json does not; (b) `sort_keys` needs BTreeMap or sorted write; (c) Python float repr (`1e-05`, `1e+16`, `1.0`) vs serde_json/ryu; (d) Python writes `NaN`/`Infinity`, serde rejects; (e) indent separators `", "`/`": "` (Python `indent` mode uses `,` + newline). Files with a `+ "\n"` suffix and sorted keys are hash-compared in places (`modules/store.py:1672` SHA1 of text) so output changes alter stored ids | High |
| zipfile | `device_library.py:1284-1446,1818,2059`, `modules/device_zip.py` device packs | `zip` crate (mature) | Append mode (`"a"`) exists in zip crate via `ZipWriter::new_append`; compression level and member order/timestamps differ; `BadZipFile` handling and zip-bomb limits (`RecursionError` catches suggest hostile-file tests) need reproducing | Medium |
| hashlib sha1/sha256 | device ids `device_library.py:132` (`"dev-" + sha1[:8]`), `history.py:744`, `profile_recovery.py:51`, `modules/store.py:1672`, `drivers.py:399`, `updater.py:323` | `sha1`, `sha2` crates | Identical bytes if the same input text is hashed; the input text (basis string, UTF-8, sorted JSON) must be byte-identical, which depends on the json/XML rows | Medium |
| difflib | `gremlin/text_diff.py:52,90` `SequenceMatcher(autojunk=False)` | `similar` crate (Ratcliff-Obershelp-like) | Different algorithm (Myers), different "matching blocks" for the same two texts; History diff display and any stored deltas would change | Medium |
| zlib + base64 | `history_profile.py:45-51` (level 9 + base64 of text), `osc_tosc.py:77` decompressobj | `flate2` / `miniz_oxide` + `base64` | Compressed bytes at level 9 can differ between zlib builds; reading old data fine, byte-equality of new data not guaranteed. `decompressobj` streaming exists in flate2 | Low |
| re (155 call sites) | patterns throughout | `regex` crate (no lookaround/backrefs); `fancy-regex` if needed | At least 2 patterns use lookahead/lookbehind: `ui/osc_option.py:34` `(?!-)...(?<!-)`; `ui/osc_device_model.py:65` named groups `(?P<..>)` (regex crate supports `(?P<name>)`). `\w`, `\d`, `\s` are Unicode in both by default but differ in details; `re.match` anchors at start only, Rust `is_match` is unanchored | Medium |
| multiprocessing.connection (AF_PIPE) | control API `gremlin/control_api.py:456-515`, device helper `gremlin/device_disable.py:339-373,650-664`, `gremlin/device_helper_protocol.py:7`, `gremlin_ctl/client.py:22,202`, `tools/gremlin_mcp/server.py` | no crate; `windows` named pipe API plus a hand reimplementation | Wire protocol: named pipe `\\.\pipe\...`, 4-byte big-endian length framing (and 8-byte long form), message-mode pipes, HMAC challenge handshake (`deliver_challenge`/`answer_challenge`, sha256 digest with `{sha256}` prefix in current CPython, md5 legacy). Authkey random per run (`secrets.token_bytes(32)`). Peers on the other side: `gremlin_ctl` (ours), the MCP server (Python), the device helper (ours). Any peer left Python (MCP server, helper, test clients) keeps working only if Rust speaks the same protocol, else all peers move too | High |
| secrets / random | `control_api.py:566-567`, `device_disable.py:553-555`, `user_script.py:1048` | `rand`, `getrandom` | none material | Low |
| subprocess | `drivers.py:441` (installers), `driver_jobs.py:69`, `input_tester/model.py:98`, `input_tester_link.py:369-373` (DETACHED_PROCESS), `screen_saver_mode.py:446`, `ui/drivers_model.py:82` (`shutdown.exe /r`), `joystick_gremlin.py:656` (PowerShell `Get-CimInstance`) | `std::process::Command` + `CommandExt::creation_flags` | Timeouts need `wait_timeout` crate; creation flags equivalent. Note `joystick_gremlin.py:656` shells out to PowerShell for a process list: could become a `windows` call | Low |
| datetime / time.strftime (19 files) | `isoformat(timespec="seconds")` `device_library.py:115`, `fromisoformat` `:120`, `compare.py:302,597-603` (`astimezone()` local zone), `strftime("%Y-%m-%d %H%M%S")` used in file names | `chrono` (or `time`) | Python `fromisoformat` (3.11+) accepts many forms (`Z`, no seconds); chrono `parse_from_rfc3339` stricter. `astimezone()` local-offset logic needs `chrono::Local`. No `zoneinfo` use found | Low-medium |
| urllib.request | `drivers.py:27,359-366` downloads with timeout, SHA256; `updater.py:22` | `ureq`/`reqwest` | TLS roots (Windows cert store vs bundled `webpki-roots`) and redirects behave differently | Low |
| winreg | `drivers.py:153-176`, `hidhide_driver.py:507` (64/32-bit views) | `winreg` crate or `windows` | `KEY_WOW64_*` views must be passed explicitly | Low |
| ctypes (62 import lines, about 25+ WinDLL sites: cfgmgr32, kernel32, shell32, setupapi, hid, dinput8, version) | `device_disable.py`, `device_paths.py:90-107` (vtable call into dinput8), `device_reset.py`, `device_watch.py:66` (CM notify callback), `hidhide_driver.py` | `windows` crate | `device_paths.py` calls DirectInput through a manual vtable (`WINFUNCTYPE`): `windows` crate has DirectInput8 COM bindings. All struct layouts are re-declared | Medium |
| uuid (74 files) | device guids everywhere | `uuid` crate | `str(uuid).upper()` vs Rust Display lowercase; braces formats; sorting of UUIDs (Python compares by 128-bit int, Rust by bytes: same) | Low |
| pathlib, tempfile, shutil, os | file layouts | `std::fs`, `tempfile`, `fs_extra` | Windows long-path, case-insensitive compare (`path.casefold()` in `hidhide_watch.py:212`), `ntpath` (5 uses) normalisation differ | Low-medium |
| logging config | `gremlin/qt_log.py`, 135 import sites | `tracing`/`log` + `tracing-subscriber` | Log format strings and rotating/log-file layout referenced by tests and the `gremlin_log` tool; format differences are user-visible in log files | Low-medium |
| dataclasses, enum, typing, abc, functools, collections, copy, weakref, contextlib | structural | native Rust | `copy.deepcopy` of profile trees needs `Clone` design | Low |
| ipaddress, socket | OSC settings validation (`ui/osc_option.py`) | `std::net` | Parsing edge cases (leading zeros, IPv6 scope) differ | Low |
| importlib (5), inspect (2) | dynamic module load: plugins, user scripts, `gremlin/ui/type_aliases.py:36` (frame inspection for `QML_IMPORT_NAME`) | none | Plugin discovery by folder disappears; user scripts still via PyO3 | Medium |
| faulthandler, traceback, atexit, gc | crash diagnostics (`diagnostics.py`, `watchdog.py`) | `std::panic`, `backtrace`, `minidump` | Python crash reports (faulthandler dump into diagnostics zip) lose their format | Low-medium |
| statistics, heapq, bisect, array, itertools, numbers | misc | std/`itertools` | none material | Low |
| sqlite3, pickle, zoneinfo | **not used** | n/a | n/a | n/a |

## Findings

| # | Finding | Evidence | Impact | Severity | What the plan must add |
|---|---|---|---|---|---|
| 1 | Control API, device helper and `gremlin_ctl` use Python's `multiprocessing.connection` protocol, with HMAC handshake | `gremlin/control_api.py:456-515`, `device_disable.py:339-373`, `gremlin_ctl/client.py:22`, `device_helper_protocol.py:7` | Rust must reimplement framing + challenge exactly, and every peer (MCP server, `gremlin_ctl`, helper, test clients) must agree; or the protocol changes and all peers move together | major | A "pipe protocol" decision: keep byte-compatible with CPython or define a new one; list the peers; add conformance tests against real `multiprocessing` |
| 2 | Profile file output is minidom `toprettyxml` of an ElementTree string | `gremlin/profile.py:1787-1788` | Byte differences change every saved profile, History diffs (`history_profile.py`), stored hashes | major | State whether bytes must match Python or only the parsed meaning. If bytes: hand-written writer with golden-file tests from current profiles. If only meaning: say History/diff behaviour is re-baselined |
| 3 | JSON written with default `ensure_ascii=True` in several files, `sort_keys` in config, SHA1 over JSON text | `device_library.py:222,528`; `modules/device_zip.py:311-326`; `config.py:284,367`; `modules/store.py:1672` | serde_json default output differs (non-ASCII, floats, key order); ids derived from hashed text would change | major | A "canonical JSON writer" owner module; golden tests; decide which ids must stay stable |
| 4 | QtCharts, QtPrintSupport/QPdfWriter, QtTextToSpeech, QtNetwork and QtWidgets are used and are not in cxx-qt-lib | `ui/device.py:13,652`; `ui/hardware_profile.py:1054-1076`; `ui/util.py:728`; `gremlin/tts.py:17`; `ui/update_model.py:22`; `joystick_gremlin.py:1054` | cxx-qt alone cannot build the UI: C++ glue we write and maintain, plus a Qt build with those modules deployed | major | A list of these as C++/replace-with-Rust items per feature: chart, print/PDF, TTS, update HTTP (use `reqwest`), app class (Widgets vs Gui) |
| 5 | Python registers action-plugin QML types at runtime | `gremlin/plugin_manager.py:210,271-294` | cxx-qt registers at build time; "plugin" folders and runtime discovery vanish | major | Say whether actions stay a folder-discovered set (not possible in Rust without dynamic libraries) or become a static compiled list; check against spec pages about plugins |
| 6 | `QJSValue` callbacks and `QQmlEngine.setObjectOwnership` | `ui/backend.py:419-420,765`, `ui/debug_mode.py:122` | not in cxx-qt-lib | minor | C++ shims listed in the C++ layer |
| 7 | pywin32 usage includes a custom tray window class, key injection, WMI process list | `ui/system_tray.py:16-18`, `gremlin/keyboard.py:15-16`, `process_monitor.py:12-13,126-129` | `windows` crate covers all, but the WMI COM call and the tray `WNDCLASS`/message loop are hand work and thread-sensitive | minor | List under the "ctypes/pywin32 to `windows`" item (the plan mentions ctypes only) |
| 8 | OSC stack: python-osc + zeroconf (pinned) | `gremlin/osc.py:336-379`, `osc_discovery.py:36`, `osc_output.py:47` | `rosc` and `mdns-sd` differ in encoding edge cases and mDNS timing; OSC wire output is user-visible to external apps | major | OSC wire compatibility tests (packet bytes golden files), mDNS interop test with the real companion apps |
| 9 | `difflib.SequenceMatcher` output feeds History diff display | `gremlin/text_diff.py:52,90` | `similar` yields different blocks | minor | Decide: port the Ratcliff-Obershelp algorithm by hand or re-baseline UI |
| 10 | Regex lookaround in 1 file; most patterns are portable | `ui/osc_option.py:34` | regex crate rejects `(?!` / `(?<!` | minor | Use `fancy-regex` or rewrite as code; audit all 155 call sites for anchoring (`re.match`) |
| 11 | Installer/packaging: PyInstaller spec with two apps and QML plugin filtering | `joystick_gremlin.spec:12-255` | The build, installer and CI jobs all change, plus Qt plugin deployment (`windeployqt`) and a bundled Python for scripts | major | A "packaging" stage (spec, installer, CI) not just code |
| 12 | `shiboken6`/`gc_guard`, `gc`, `faulthandler` machinery exists only for Python+PySide | `gremlin/gc_guard.py:28`, `diagnostics.py`, `watchdog.py` | Those modules do not port; crash-report format changes | minor | Mark as "retire, not port"; define new crash report |
| 13 | User scripts import PySide6 inside `user_script.py` and the control API | `gremlin/user_script.py:35`, `control_api.py:1001` | PyO3 embedding means shipping Python and (if scripts use Qt types) PySide6 beside a cxx-qt app: second Qt binding in one process | major | Confirm what the script API exposes (no Qt types) and say so in the plan |
| 14 | Floats formatted with Python `str()` or `repr` when written to XML/JSON (not found in the 4 `set(..., str(...))` sites, which are ids) | counted in `profile.py`, `config.py` | float round-trip text (`0.1`, `1e-05`) differs in Rust `Display` | minor (unverified how many float fields are saved as text) | A shared `format_float` that matches Python repr; golden tests |

## Not in the plan yet

- Pipe protocol decision and peers list (finding 1).
- Byte-compatibility policy for saved files: profile XML, config JSON, device-pack zips, history files (findings 2, 3, 14).
- C++ shim layer inventory for cxx-qt (finding 4, 6) and a Qt build with QtCharts/QtPrintSupport/QtTextToSpeech/QtNetwork if kept.
- Runtime plugin registration vs compiled actions (finding 5).
- Packaging, installer, CI and Qt deployment (finding 11).
- Crate choices and a pin policy (`rosc`, `mdns-sd`, `quick-xml`, `serde_json`, `zip`, `similar`, `chrono`, `windows`).
- Retired modules list (gc_guard, shiboken, faulthandler) so tests are not "ported" needlessly.

## Unverified

- Whether cxx-qt-lib 0.7+ binds `QJSValue`, `QApplication`, `QImageReader`, `QBuffer`, `QQuickItem` helpers (from memory; needs a check of the crate docs).
- Exact current CPython handshake details (digest prefix, message sizes); read `multiprocessing/connection.py` of 3.13 before writing the Rust side.
- Whether the profile XML reader depends on minidom whitespace conventions; whether any code compares saved XML bytes (History does compare strings: not traced).
- How many saved fields are floats written as text.
- Which QtCharts features QML actually uses (one `import QtCharts` found in `qml/`).
- Whether user scripts see any Qt types (PySide6 import in `user_script.py:35` not traced).
- `jsonschema` error messages shown to users.
