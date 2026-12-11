# RP-SPIKE: PySide6 and cxx-qt in one process (decision 5a)

Agent C-SPIKE, 2026-12-11, 12:40 to 12:51. Code: `rust/spike/` (crate, `run_spike.py`,
`probe_invoke.py`, `qml/Main.qml`). Every statement below comes from a run or a file read in
this session; the one unverified item is labelled.

## Verdict

**Yes: PySide6 6.11.2 and a cxx-qt 0.10 library share one process, one set of Qt DLLs and one
QML engine.** A cxx-qt `#[qml_element]` type, built as a PyO3 extension module against
`C:\Qt\6.11.2\msvc2022_64`, registers into Qt's global type registry. PySide6's
`QQmlApplicationEngine` then loads `import Gremlin.Spike` and creates the type. QML, Python and
Rust talk to each other in both directions. A signal emitted from a Rust-spawned thread arrives
queued on the main thread. The process exits with code 0. All 36 checks in the recommended
arrangement passed, and 10 repeat runs passed with exit 0 and no fault (about 0.8 s each).
A single QML file can mix a Python (PySide6) QML type and a Rust QML type that are bound to each
other. So screens can move to Rust one at a time; the UI does not need a single cut-over.

There are three conditions, each covered under "What failed and why":

1. PySide6 must load first and supply the Qt DLLs. Add PySide6's folder with
   `os.add_dll_directory` before importing the Rust module. The DLLs must never come from
   `C:\Qt`.
2. Integer types in Rust signatures must use Qt's typedef names (`qint32`, `qint64`). Plain
   `i32` shows up as `::std::int32_t`, which QML accepts but PySide6 cannot convert.
3. In QML, expose Rust objects to Python as `QtObject` (that is, `QObject*`), not as their own
   class type.

## Set-up

- Rust 1.100.1 (msvc), cxx-qt / cxx-qt-lib / cxx-qt-build 0.10.0 (cxx-qt-lib feature `qt_full`),
  cxx 1.0.206, pyo3 0.30.1. The crate is a `cdylib`; `run_spike.py` copies it to
  `gremlin_spike.pyd`.
- The build ran with `QMAKE=C:\Qt\6.11.2\msvc2022_64\bin\qmake.exe` and `PYO3_PYTHON` set to
  the Poetry venv Python. vcvars was not needed because the cc crate found MSVC 14.44 itself.
  Build output lines for Qt 6.11 included `cxxqt_qt_version_at_least_6_11`, so cxx-qt 0.10
  detects and builds against Qt 6.11. This answers RP-UIBRIDGE open question "cxx-qt 0.10
  builds against Qt 6.11", but only for this small crate.
- The built DLL imports these Qt DLLs by base name: `Qt6Core.dll`, `Qt6Gui.dll`, `Qt6Qml.dll`
  (checked with `dumpbin /dependents`).
- `C:\Qt` and PySide6's Qt DLLs are the same build. `Qt6Core.dll` has the same size
  (10,363,704 bytes), the same link time stamp (6A7CF959) and the same code size in both
  places. `cmp` shows they differ only in the PE checksum and from offset 0x9DF400 onward, which
  is the Authenticode certificate directory. Qt6Qml and Qt6Gui also have the same size and
  different hashes (not compared byte by byte).

## Build times

| Step | Time |
|---|---|
| `cargo fetch` (all crates) | under 1 min |
| First `cargo build --release` (cxx-qt, cxx-qt-lib with qt_full, pyo3, moc, qmlcachegen) | 1 min 03 s |
| Incremental rebuild after changing the bridge | 6 s |
| `run_spike.py` (3 child processes) | about 3 s; one child about 0.8 s |

The `.pyd` is 857 KB.

## Checks (arrangement "pyside-first": PySide6 imported first, PySide6 folder on the DLL path)

| # | Check | Result |
|---|---|---|
| 1 | Exactly one `Qt6Core.dll` loaded, from PySide6's folder; no Qt DLL loaded twice | PASS |
| 2 | Rust code bound to PySide6's `Qt6Core.dll` (`GetModuleHandleEx` on `qVersion` from the Rust side) | PASS |
| 3 | `qVersion()` from Rust == PySide6 (`6.11.2`) | PASS |
| 4 | `cxx_qt::init_crate!` + `init_qml_module!("Gremlin.Spike")` called from a PyO3 function; `qmlTypeId("Gremlin.Spike",1,0,"SpikeObject")` = 99 | PASS |
| 5 | PySide6's engine loads a QML file with `import Gremlin.Spike` and creates `SpikeObject {}`; no QML warnings | PASS |
| 6 | Rust-made object (`new SpikeObject` in C++) wrapped by `shiboken6.wrapInstance(ptr, QObject)`; class name `SpikeObject` | PASS |
| 7 | Rust/C++ receives PySide6's engine pointer (`shiboken6.getCppPointer`) and calls `rootContext()->setContextProperty`; QML uses it (`rustCtx.add(4,5)` = 9) | PASS |
| 8 | QML calls a Rust invokable (`add(2,3)` = 5) | PASS |
| 9 | Python sets a Rust property (`setProperty("counter", 41)`); QML binding text updates | PASS |
| 10 | QML assigns a Rust property | PASS |
| 11 | Python invokes a Rust slot (`bump`); the Rust signal reaches the QML handler; the property change reaches the QML binding | PASS |
| 12 | Rust signal reaches a Python slot (qint32- and qint64-typed signals) | PASS |
| 13 | Mixed file: a PySide6 `qmlRegisterType` type bound to a Rust property, and a Rust property bound to the Python type (8 to 16) | PASS |
| 14 | Rust `std::thread` worker → `CxxQtThread::queue` → signal; arrives queued, handled on the Qt main thread (worker reports `on_main=false`, handler `true`); QML and a Python slot both get it | PASS |
| 15 | Python QObject (custom `Property`) reaches Rust as `QVariant(QObject*)`; C++ reads its class and property | PASS |
| 16 | Python QObject* passed to Rust by raw pointer; Rust sets a dynamic property that Python reads back | PASS |
| 17 | Python list and dict (context properties) reach Rust as `QVariantList` and `QVariantMap` | PASS |
| 18 | JS object and array literals reach Rust `QMap<QString,QVariant>` / `QList<QVariant>` parameters | PASS |
| 19 | A Rust thread queuing to an object already deleted from Python does not crash (`queue(...).ok()`) | PASS |
| 20 | At the end every `Qt6*.dll` (9) comes from one folder, and the QML/platform plugins (`qtquick2plugin.dll`, `qoffscreen.dll`) come from the same install | PASS |
| 21 | Engine deleted, `app.exec()` returns, process exit code 0 (10 repeat runs: all 0, no faulthandler output) | PASS |
| 22 | Arrangement "no-pyside-dll": with no Qt folder available, the Rust module refuses to import (`DLL load failed`) instead of loading a stray Qt | PASS |

## What crossed between Python, QML and Rust

| Value | Route | Arrived as |
|---|---|---|
| int, QString, bool | signal and property, all routes | works when the Rust type is `qint32`/`qint64`/`QString`/`bool` |
| `i32` (Rust) | QML ↔ Rust | works |
| `i32` (Rust) | Python ↔ Rust signal/invokable | **fails**: see below |
| Python QObject subclass | QML → Rust `QVariant` | `QObject*`; class name and properties readable |
| Python QObject subclass | raw pointer (`getCppPointer`) → Rust | `QObject*`; read and write |
| Rust QObject | Rust → Python | `wrapInstance(ptr, QObject)`; dynamic properties, slots and signals by name |
| PySide6 engine | Python → Rust | `QQmlApplicationEngine*` by pointer |
| Python list / dict | context property → Rust `QVariant` | `QVariantList` / `QVariantMap` (dict keys come back sorted: `z,y` → `y,z`) |
| JS `{...}` / `[...]` literal | QML → Rust `QVariant` parameter | `QJSValue` (opaque to Rust) |
| JS `{...}` / `[...]` literal | QML → Rust `QVariantMap` / `QVariantList` parameter | converted; map keys sorted (`{b,a}` → `a,b`) |

## What failed and why

1. **Rust `i32` in signatures is not usable from Python.** cxx writes `i32` as
   `::std::int32_t`, and moc keeps that text in the meta-object (`bumped(::std::int32_t)`,
   `add(::std::int32_t,::std::int32_t)`). QML resolves it to an int, so the QML side works.
   PySide6 looks the type up by name and fails:
   - a Python slot on the signal gets `TypeError: Cannot call meta function
     "slot(::std::int32_t)" ... cannot be converted`;
   - `invokeMethod(add, Q_ARG(int,...))` gives `QMetaMethod invocation failed`;
   - `obj.add(2,3)` gives `Unknown return type ... ::std::int32_t` (see `probe_invoke.py`).

   The fix used here is a small `ExternType` newtype with `type_id!("qint32")`, which moc writes
   as `int`, or cxx-qt-lib's `qint64` (`qlonglong`). Both reached Python. During the
   mixed-language period, every Rust signature that Python touches must use these.
2. **A QML property typed as the Rust class cannot be read from Python.**
   `property alias rustAlias: rust` raised `Can't find converter for 'SpikeObject*'`, because
   shiboken has no wrapper type for it. `property QtObject rustObj: rust` works, as does
   `findChild`.
3. **JS literals passed to a plain `QVariant` parameter arrive as `QJSValue`.** cxx-qt-lib has no
   `QJSValue`, so Rust cannot read them. Typing the parameter as `QMap<QString,QVariant>` or
   `QList<QVariant>` makes the engine convert them. `QVariantMap` sorts keys, which confirms
   RP-UIBRIDGE finding 2.
4. **Import order matters.** A test script that imported only `QtCore`/`QtGui` before
   `gremlin_spike` failed with `DLL load failed`, because `Qt6Qml.dll` was not loaded yet and
   PySide6's folder is not on the DLL search path. `os.add_dll_directory(<PySide6 folder>)`
   before the import fixes it. Rust then binds to PySide6's DLLs (verified).
5. **Arrangement "rust-first" (informational).** This arrangement adds `C:\Qt\...\bin` to the
   DLL path and imports the Rust module before PySide6. It loads `Qt6Core/Gui/Qml/Network` from
   `C:\Qt`, but `Qt6Quick`, `Qt6QmlModels`, `Qt6OpenGL` and the QML and platform plugins come
   from PySide6's folder. The result is a mixed install. Every functional check still passed,
   because the two builds are byte-identical apart from signatures. The "one folder" checks
   failed, as they should. Do not rely on it: any version mismatch between the two installs
   would mix two Qt builds in one process. Shipping must never put `C:\Qt` (or any second Qt) on
   the path.

Not tested (unverified): two copies of `Qt6Core.dll` loaded at once. The Windows loader reuses
an already-loaded DLL by base name for these imports, so that case only arises if something
loads a Qt DLL by full path from a second folder. Nothing here does.

## How registration works (for the plan)

- Registration is process-global. A PyO3 function calls `cxx_qt::init_crate!(gremlin_spike)` and
  `cxx_qt::init_qml_module!("Gremlin.Spike")`, which are the static QML module's init functions.
  Any engine created afterwards, including PySide6's, resolves the import. The Python side did
  not need any engine pointer for this.
- A C++ shim (`src/shim.cpp`, built by `CxxQtBuilder::cpp_file`) did the work that cxx-qt-lib
  does not bind: `setContextProperty`, `qmlTypeId`, `QVariant::typeName`, and checking the
  thread and loaded module. This confirms that the shim pattern from RP-UIBRIDGE (findings 4, 9
  and 11) builds cleanly in the same crate.

## Recommendation for stage H (UI move)

- Plan the UI move screen by screen inside the PySide6 process, not as one cut-over. Build the
  Rust UI crate against a `C:\Qt` (or aqtinstall) copy of exactly the PySide6 version, but load
  it at run time from PySide6's folder (`os.add_dll_directory`, import after PySide6). Never
  ship a second Qt. Add a start-up guard that compares Rust `qVersion()` and the
  `Qt6Core.dll` path with PySide6's and refuses to start on a mismatch, because "every PySide6
  upgrade must be matched" (RP-UIBRIDGE finding 14).
- Bridge type rules while both languages run: Qt typedef integers (`qint32`/`qint64`) in any
  signature Python touches; `QVariantMap`/`QVariantList` parameters for JS literals (no
  `QJSValue`); Rust objects exposed to Python as `QtObject`.
- Use `CxxQtThread::queue(...).ok()` for every worker-to-UI hop. It behaved correctly when the
  target object was already deleted.
- This keeps RP-UIBRIDGE option (b) for user action plugins (PySide6 kept in-process) technically
  open. The decision is the user's.
- Still open: more than one QML module URI per crate, `QQuickItem`-level shims, and a test with
  the real app's QML instead of a toy file. A one-screen pilot inside the real program would
  settle these.
