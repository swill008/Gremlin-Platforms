"""Spike: PySide6 and a cxx-qt (Rust) extension module in one process.

Run with no arguments to run every arrangement as a child process and
report each one's checks and exit code. A child runs one arrangement:

  pyside-first   import PySide6 first; the Rust module binds to PySide6's Qt DLLs
  rust-first     import the Rust module first with C:\\Qt on the DLL path,
                 then PySide6 (which then gets C:\\Qt's DLLs)
  no-pyside-dll  import the Rust module first with no Qt folder on the DLL path
                 (expected to fail to load: shows the module needs a Qt to bind to)
"""

import ctypes
import ctypes.wintypes as wt
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
QT_BIN = r"C:\Qt\6.11.2\msvc2022_64\bin"
BUILT = os.path.join(HERE, "target", "release", "gremlin_spike.dll")
PYD = os.path.join(HERE, "gremlin_spike.pyd")

results = []


def check(name, ok, detail=""):
    results.append(ok)
    print(f"{'PASS' if ok else 'FAIL'}  {name}" + (f"  [{detail}]" if detail else ""), flush=True)


def loaded_qt_modules():
    """Full paths of every loaded module whose name starts with Qt6 (psapi)."""
    psapi = ctypes.WinDLL("psapi")
    k32 = ctypes.WinDLL("kernel32")
    k32.GetCurrentProcess.restype = wt.HANDLE
    proc = k32.GetCurrentProcess()
    arr = (wt.HMODULE * 2048)()
    needed = wt.DWORD()
    psapi.EnumProcessModulesEx.argtypes = [wt.HANDLE, ctypes.POINTER(wt.HMODULE), wt.DWORD,
                                           ctypes.POINTER(wt.DWORD), wt.DWORD]
    psapi.EnumProcessModulesEx(proc, arr, ctypes.sizeof(arr), ctypes.byref(needed), 3)
    psapi.GetModuleFileNameExW.argtypes = [wt.HANDLE, wt.HMODULE, wt.LPWSTR, wt.DWORD]
    out = []
    for i in range(needed.value // ctypes.sizeof(wt.HMODULE)):
        buf = ctypes.create_unicode_buffer(1024)
        psapi.GetModuleFileNameExW(proc, arr[i], buf, 1024)
        low = buf.value.lower()
        if (os.path.basename(low).startswith("qt6") or "\\pyside6\\" in low
                or "\\shiboken6" in low or low.startswith("c:\\qt\\")):
            out.append(buf.value)
    return sorted(out)


def spin(app, until, timeout=5.0):
    end = time.monotonic() + timeout
    while not until() and time.monotonic() < end:
        app.processEvents()
        time.sleep(0.01)
    return until()


def child(mode):
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    # Keep any Qt folder off PATH so only the arrangement under test supplies DLLs.
    os.environ["PATH"] = os.pathsep.join(
        p for p in os.environ["PATH"].split(os.pathsep) if "qt" not in p.lower())
    sys.path.insert(0, HERE)
    print(f"--- arrangement: {mode}", flush=True)

    if mode == "no-pyside-dll":
        try:
            import gremlin_spike  # noqa: F401
            check("Rust module refuses to load with no Qt available", False, "it loaded")
        except ImportError as exc:
            check("Rust module refuses to load with no Qt available", True, str(exc)[:120])
        return 0 if all(results) else 1

    if mode == "rust-first":
        os.add_dll_directory(QT_BIN)
        import gremlin_spike
        from PySide6 import QtCore, QtGui, QtQml
    else:
        import PySide6
        from PySide6 import QtCore, QtGui, QtQml
        # Without this the import works only if PySide6 has already loaded every Qt DLL
        # the Rust module links (Qt6Core, Qt6Gui, Qt6Qml); with it, the loader finds the
        # rest in PySide6's own folder, never in C:\Qt.
        os.add_dll_directory(os.path.dirname(PySide6.__file__))
        import gremlin_spike
    import PySide6
    import shiboken6

    pyside_dir = os.path.dirname(PySide6.__file__)
    app = QtGui.QGuiApplication([sys.argv[0]])
    warnings = []
    QtCore.qInstallMessageHandler(lambda t, c, m: warnings.append(m))

    # 1. one set of Qt DLLs
    mods = [m for m in loaded_qt_modules() if os.path.basename(m).lower().startswith("qt6")]
    core = [m for m in mods if os.path.basename(m).lower() == "qt6core.dll"]
    print("loaded Qt modules:\n  " + "\n  ".join(mods), flush=True)
    check("exactly one Qt6Core.dll loaded", len(core) == 1, "; ".join(core))
    check("no Qt DLL loaded twice (by base name)",
          len({os.path.basename(m).lower() for m in mods}) == len(mods))
    rust_core = gremlin_spike.qtcore_path()
    expect_dir = QT_BIN if mode == "rust-first" else pyside_dir
    check("Rust code bound to the expected Qt6Core.dll",
          os.path.normcase(os.path.dirname(rust_core)) == os.path.normcase(expect_dir), rust_core)
    check("Rust qVersion() == PySide6 qVersion()",
          gremlin_spike.qt_version() == QtCore.qVersion(),
          f"{gremlin_spike.qt_version()} / {QtCore.qVersion()}")

    # 2. type registration from Rust into the global registry PySide6's engine uses
    gremlin_spike.init_qml()
    tid = gremlin_spike.qml_type_id("Gremlin.Spike", "SpikeObject")
    check("qmlTypeId(Gremlin.Spike 1.0 SpikeObject) registered", tid >= 0, f"id={tid}")

    engine = QtQml.QQmlApplicationEngine()

    # 3. Rust-made object put into PySide6's engine by Rust (engine pointer crosses)
    rust_ptr = gremlin_spike.new_object()
    rust_ctx = shiboken6.wrapInstance(rust_ptr, QtCore.QObject)
    rust_ctx.setParent(engine)
    check("Rust-made object wraps as a PySide6 QObject",
          rust_ctx.metaObject().className() == "SpikeObject", rust_ctx.metaObject().className())
    engine_ptr = shiboken6.getCppPointer(engine)[0]
    check("Rust sets a context property on PySide6's engine",
          gremlin_spike.set_context_property(engine_ptr, "rustCtx", rust_ptr))

    # Python-made values for QML -> Rust
    class PyThing(QtCore.QObject):
        def __init__(self):
            super().__init__()
            self._v = "py-made"
            self.setObjectName("pyThing")

        @QtCore.Property(str, constant=True)
        def pyValue(self):
            return self._v

    class PyCounter(QtCore.QObject):
        valueChanged = QtCore.Signal()

        def __init__(self, parent=None):
            super().__init__(parent)
            self._value = 0

        def _get(self):
            return self._value

        def _set(self, v):
            if v != self._value:
                self._value = v
                self.valueChanged.emit()

        value = QtCore.Property(int, _get, _set, notify=valueChanged)
        doubled = QtCore.Property(int, lambda self: self._value * 2, notify=valueChanged)

    QtQml.qmlRegisterType(PyCounter, "Gremlin.PySpike", 1, 0, "PyCounter")
    py_obj = PyThing()
    ctx = engine.rootContext()
    ctx.setContextProperty("pyObj", py_obj)
    ctx.setContextProperty("pyList", [1, "a", 2.5])
    ctx.setContextProperty("pyDict", {"z": 1, "y": "two"})

    engine.load(QtCore.QUrl.fromLocalFile(os.path.join(HERE, "qml", "Main.qml")))
    roots = engine.rootObjects()
    check("QML with 'import Gremlin.Spike' loads in PySide6's engine",
          len(roots) == 1, "; ".join(warnings[-3:]))
    if not roots:
        return 1
    root = roots[0]

    # 4. QML -> Rust: invokable on QML-created and Rust-created objects
    check("QML calls Rust invokable (SpikeObject.add(2,3))", root.property("addResult") == 5,
          str(root.property("addResult")))
    check("QML calls invokable on Rust-made context object", root.property("ctxAddResult") == 9,
          str(root.property("ctxAddResult")))

    # A property typed as the Rust class itself has no shiboken converter.
    try:
        root.property("rustAlias")
        check("known limit: SpikeObject*-typed property readable from Python", True,
              "now converts")
    except RuntimeError as exc:
        print(f"NOTE  SpikeObject*-typed property not readable from Python: {exc}", flush=True)
    rust = root.property("rustObj")  # typed QtObject (QObject*) in QML
    check("Python gets the QML-created Rust object", rust is not None and
          rust.metaObject().className() == "SpikeObject",
          rust.metaObject().className() if rust is not None else "None")

    # 5. Python -> Rust property set; Rust -> QML property change notification
    rust.setProperty("counter", 41)
    label = root.findChild(QtCore.QObject, "label")
    check("Python sets Rust property; QML binding updates",
          label.property("text") == "counter=41", label.property("text"))
    QtCore.QMetaObject.invokeMethod(root, "setFromQml", QtCore.Q_ARG("QVariant", 7))
    check("QML sets Rust property", rust.property("counter") == 7, str(rust.property("counter")))

    # 6. Rust signal -> QML handler and -> Python slot
    got = {"i32": [], "q32": [], "q64": [], "thread": []}
    mo = rust.metaObject()
    for i in range(mo.methodOffset(), mo.methodCount()):
        print("    meta method:", bytes(mo.method(i).methodSignature()).decode(), flush=True)
    QtCore.QObject.connect(rust, QtCore.SIGNAL("bumped(::std::int32_t)"),
                           lambda v: got["i32"].append(v))
    QtCore.QObject.connect(rust, QtCore.SIGNAL("bumpedQ32(qint32)"),
                           lambda v: got["q32"].append(v))
    QtCore.QObject.connect(rust, QtCore.SIGNAL("bumpedQ64(qint64)"),
                           lambda v: got["q64"].append(v))
    QtCore.QObject.connect(rust, QtCore.SIGNAL("threadDone(QString,bool)"),
                           lambda t, m: got["thread"].append((t, m)))
    QtCore.QMetaObject.invokeMethod(rust, "bump")
    check("Python invokes Rust slot; Rust signal reaches QML handler",
          root.property("lastBumped") == 8, str(root.property("lastBumped")))
    print(f"NOTE  Rust i32 signal (::std::int32_t) to Python slot: {got['i32']}", flush=True)
    check("Rust qint32-typed signal reaches a Python slot", got["q32"] == [8], str(got["q32"]))
    check("Rust qint64-typed signal reaches a Python slot", got["q64"] == [8], str(got["q64"]))
    check("Rust property change seen by QML after bump",
          label.property("text") == "counter=8", label.property("text"))
    pyc = root.findChild(QtCore.QObject, "pyc")
    check("mixed QML file: Rust property -> Python QML type binding",
          pyc.property("value") == 8, str(pyc.property("value")))
    check("mixed QML file: Python QML type -> Rust property binding",
          root.property("mixedRust2") == 16, str(root.property("mixedRust2")))

    # 7. signal from a Rust-spawned thread, queued onto the main thread
    QtCore.QMetaObject.invokeMethod(root, "startThread")
    arrived = spin(app, lambda: root.property("threadSignals") >= 1)
    text = root.property("threadText")
    check("Rust thread signal arrives (queued) in QML", arrived, text)
    check("Rust thread signal handled on the Qt main thread", bool(root.property("threadOnMain")))
    check("worker ran off the main thread", "worker_on_main=false" in text, text)
    check("Rust-thread property change visible", rust.property("message") == text)
    check("Rust thread signal (QString,bool) reaches a Python slot",
          len(got["thread"]) == 1 and got["thread"][0][1] is True, str(got["thread"]))

    # 8. values from Python/QML into Rust (QVariant)
    out = QtCore.QMetaObject.invokeMethod(root, "describeAll", QtCore.Qt.DirectConnection,
                                          QtCore.Q_RETURN_ARG("QVariant"))
    described = root.property("described").toVariant()  # a QML var array reads as QJSValue
    for line in described:
        print("    describeVariant ->", line, flush=True)
    check("Python QObject crosses to Rust as QVariant(QObject*)",
          any("class=PyThing" in d and "pyValue=py-made" in d for d in described))
    print(f"NOTE  JS literals into a QVariant parameter arrive as: {described[1].split()[0]}, "
          f"{described[2].split()[0]}", flush=True)
    check("Python list context property crosses as QVariantList",
          described[6].startswith("QVariantList"), described[6])
    check("Python dict context property crosses as QVariantMap",
          described[7].startswith("QVariantMap"), described[7])
    check("JS object literal -> QVariantMap parameter", described[8].startswith("map keys"),
          described[8])
    check("JS array literal -> QVariantList parameter", described[9].startswith("list len=3"),
          described[9])
    check("Python dict/list -> QVariantMap/QVariantList parameters",
          described[10].startswith("map keys") and described[11].startswith("list len=3"),
          f"{described[10]} / {described[11]}")
    del out

    # 9. Python QObject pointer straight into Rust/C++
    info = gremlin_spike.qobject_info(shiboken6.getCppPointer(py_obj)[0])
    check("Python QObject* passed to Rust by pointer", "pyValue=py-made" in info, info)
    check("Rust sets a property Python reads back",
          py_obj.property("fromRust") == "hello from rust", str(py_obj.property("fromRust")))

    real_warnings = [w for w in warnings
                     if "offscreen" not in w.lower() and "font" not in w.lower()]
    check("no QML warnings", not real_warnings, "; ".join(real_warnings[:3]))

    # 10. a Rust worker thread that outlives its object: queue() must fail quietly
    doomed = shiboken6.wrapInstance(gremlin_spike.new_object(), QtCore.QObject)
    QtCore.QMetaObject.invokeMethod(doomed, "startThreadEmit")
    shiboken6.delete(doomed)
    del doomed
    spin(app, lambda: False, timeout=0.5)
    check("Rust thread queuing to a deleted object does not crash", True)

    all_end = loaded_qt_modules()
    print("Qt/PySide6 DLLs loaded at end:\n  " + "\n  ".join(all_end), flush=True)
    qt6 = [m for m in all_end if os.path.basename(m).lower().startswith("qt6")]
    qt6_dirs = {os.path.normcase(os.path.dirname(m)) for m in qt6}
    check("at end: every Qt6*.dll from one folder, none loaded twice",
          len(qt6_dirs) == 1 and len({os.path.basename(m).lower() for m in qt6}) == len(qt6),
          f"{len(qt6)} Qt6 DLLs from {sorted(qt6_dirs)}")
    plugins = [m for m in all_end
               if "\\plugins\\" in m.lower() or "\\qml\\" in m.lower()]
    core_root = os.path.dirname(os.path.normcase(rust_core))
    if mode == "rust-first":
        core_root = os.path.dirname(core_root)  # bin folder -> install root
    check("at end: QML/platform plugin DLLs come from the same Qt install as Qt6Core",
          all(os.path.normcase(m).startswith(core_root) for m in plugins),
          "; ".join(plugins))

    # 11. clean shutdown
    del rust, label, root, roots
    engine.deleteLater()
    del engine
    app.processEvents()
    QtCore.QTimer.singleShot(0, app.quit)
    app.exec()
    print("--- reached end of child; exiting", flush=True)
    return 0 if all(results) else 1


def main():
    if not os.path.exists(BUILT):
        print("build first: cargo build --release", flush=True)
        return 2
    shutil.copyfile(BUILT, PYD)
    overall = True
    for mode in ("pyside-first", "rust-first", "no-pyside-dll"):
        proc = subprocess.run([sys.executable, "-X", "faulthandler", __file__, mode],
                              capture_output=True, text=True, timeout=60)
        print(proc.stdout, end="", flush=True)
        if proc.stderr.strip():
            print("stderr:\n" + proc.stderr.strip(), flush=True)
        clean = proc.returncode == 0
        print(f"{'PASS' if clean else 'FAIL'}  [{mode}] process exit code {proc.returncode:#x}\n",
              flush=True)
        if mode == "rust-first":
            # Informational: shows what happens if the Rust module's Qt wins the load race.
            print("INFO  [rust-first] is informational, not part of the verdict\n", flush=True)
        else:
            overall &= clean
    print("SPIKE " + ("PASS" if overall else "FAIL") + " (verdict = pyside-first + no-pyside-dll)",
          flush=True)
    return 0 if overall else 1


if __name__ == "__main__":
    sys.exit(child(sys.argv[1]) if len(sys.argv) > 1 else main())
