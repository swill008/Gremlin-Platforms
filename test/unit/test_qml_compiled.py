# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""01 S244: QML compiled at build time, and the checks setting 22 a) asks for first.

* Always (no build, no Qt, no program): the ui crate's build script compiles the QML
  of every folder the package ships QML from, before its C++ build.
* Run by the lead at the batch build, each skipped unless its variable is set, each
  with a hard time limit; run them alone (the build check puts a broken file in qml/):
  - GREMLIN_QMLAOT_BUILD=1: a QML file with an error stops the build (the package's
    own cargo command, tools/package_native.py, in CARGO_TARGET_DIR's warm folder;
    the next build runs the ui build script again, so its C++ compiles again);
  - GREMLIN_QMLAOT_EXE=<the built program exe>: a started test copy makes no QML
    cache (Qt's cache is pointed at a folder of this test, after a check that this
    Qt honours QML_DISK_CACHE_PATH), and live preview (Qt's qmlpreview with the
    preview service, 01 S220) still shows a changed QML file in the running copy.
  Work folders go below GREMLIN_QMLAOT_WORK (default E:/RustBuild/qmlaot-check),
  never on C:.
"""

from __future__ import annotations

import os
import pathlib
import re
import shutil
import sys
import time
import uuid
from collections.abc import Callable
from typing import Any

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(_ROOT / "tools"))
try:
    import package_native as pn  # type: ignore[import-not-found]
    import test_copy as tc  # type: ignore[import-not-found]
finally:
    sys.path.remove(str(_ROOT / "tools"))

BUILD_RS = _ROOT / "native" / "crates" / "ui" / "build.rs"

_BUILD = os.environ.get("GREMLIN_QMLAOT_BUILD")
_EXE = os.environ.get("GREMLIN_QMLAOT_EXE")
_WORK = pathlib.Path(
    os.environ.get("GREMLIN_QMLAOT_WORK") or "E:/RustBuild/qmlaot-check"
)

# Hard limits, in seconds.
BUILD_LIMIT_S = 1200
START_LIMIT_S = 90
PREVIEW_LIMIT_S = 60
QT_TOOL_LIMIT_S = 30
# After the main window is up: Qt writes a file's cache right after compiling it.
CACHE_SETTLE_S = 3

PROBE = _ROOT / "qml" / "QmlCompiledProbeS244.qml"
BROKEN_QML = "import QtQuick\nItem {\n    width: 10\n"
MARKER = "qmlaot-preview-marker"


def _qml_roots() -> list[str]:
    text = BUILD_RS.read_text(encoding="utf-8")
    found = re.search(r"const QML_ROOTS: &\[&str\] = &\[(.*?)\];", text, re.S)
    assert found, f"{BUILD_RS} has no QML_ROOTS: the build compiles no QML (01 S244)"
    return re.findall(r'"([^"]+)"', found.group(1))


def test_the_build_compiles_the_qml_of_every_shipped_folder() -> None:
    shipped = sorted(d for d in pn.DATA_DIRS if any((_ROOT / d).rglob("*.qml")))
    assert sorted(_qml_roots()) == shipped
    main = BUILD_RS.read_text(encoding="utf-8").split("fn main()", 1)[1]
    assert "compile_qml();" in main, "main() never compiles the QML"
    assert main.index("compile_qml();") < main.index("new_qml_module"), (
        "the QML compiles after the C++, so a QML error is found late"
    )


# --- the lead's checks at the batch build ------------------------------------


def _qt_bin() -> pathlib.Path:
    qmake = os.environ.get("QMAKE")
    return pathlib.Path(qmake).parent if qmake else pn.DEFAULT_QT_DIR / "bin"


def _work(name: str) -> pathlib.Path:
    folder = (_WORK / f"{name}-{uuid.uuid4().hex[:8]}").resolve()
    assert folder.drive.upper() != "C:", f"{folder}: work folders never go on C:"
    folder.mkdir(parents=True)
    return folder


def _wait_for(check: Callable[[], bool], limit_s: float) -> bool:
    deadline = time.monotonic() + limit_s
    while time.monotonic() < deadline:
        if check():
            return True
        time.sleep(0.25)
    return bool(check())


def _wait_for_main_window(copy: Any) -> None:  # noqa: ANN401 (a tools/test_copy.py TestCopy)
    def shown() -> bool:
        try:
            rows = copy.call("window.list")
        except tc.ctl.ClientError:
            return False  # not answering yet
        return any(r.get("visible") and not r.get("popup") for r in rows)

    assert _wait_for(shown, START_LIMIT_S), "the main window did not show"
    copy.call("wait.idle", {"timeout_s": 10})


def _read(path: pathlib.Path) -> str:
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


@pytest.mark.skipif(
    not _BUILD, reason="the lead sets GREMLIN_QMLAOT_BUILD=1 at the batch build"
)
def test_a_qml_error_stops_the_build() -> None:
    PROBE.unlink(missing_ok=True)  # an interrupted earlier run
    PROBE.write_text(BROKEN_QML, encoding="utf-8")
    env = dict(os.environ)
    env.setdefault("PYO3_PYTHON", sys.executable)
    env.setdefault("QMAKE", str(pn.DEFAULT_QT_DIR / "bin" / "qmake.exe"))
    try:
        done = proc_tree.run(
            pn.cargo_command(),
            cwd=pn.NATIVE,
            env=env,
            text=True,
            errors="replace",
            timeout=BUILD_LIMIT_S,
        )
    finally:
        PROBE.unlink(missing_ok=True)
    said = done.stdout + done.stderr
    assert done.returncode != 0, "the build passed with a broken QML file in qml/"
    assert "QML errors stop the build" in said, said[-4000:]
    assert f"qml/{PROBE.name}" in said, said[-4000:]


def _check_qt_honours_cache_path(folder: pathlib.Path) -> None:
    """Without this, an empty cache folder could only mean Qt wrote somewhere else."""
    probe = folder / "Probe.qml"
    probe.parent.mkdir(parents=True)
    probe.write_text(
        "import QtQuick\n"
        "Item { Timer { interval: 200; running: true; onTriggered: Qt.quit() } }\n",
        encoding="utf-8",
    )
    cache = folder / "cache"
    env = dict(os.environ, QML_DISK_CACHE_PATH=str(cache), QT_QPA_PLATFORM="offscreen")
    proc_tree.run(
        [str(_qt_bin() / "qml.exe"), str(probe)],
        env=env,
        timeout=QT_TOOL_LIMIT_S,
    )
    assert any(p.is_file() for p in cache.rglob("*")), (
        f"Qt's qml tool wrote no cache to QML_DISK_CACHE_PATH ({cache}): this Qt "
        "does not honour it, so the program check would prove nothing"
    )


@pytest.mark.skipif(
    not _EXE, reason="the lead sets GREMLIN_QMLAOT_EXE at the batch build"
)
def test_a_started_copy_makes_no_qml_cache(monkeypatch: pytest.MonkeyPatch) -> None:
    work = _work("no-cache")
    _check_qt_honours_cache_path(work / "qt-check")
    cache = work / "qmlcache"
    monkeypatch.setenv("QML_DISK_CACHE_PATH", str(cache))  # the copy inherits it
    with tc.start(work / "home", exe=_EXE, timeout_s=START_LIMIT_S) as copy:
        _wait_for_main_window(copy)
        time.sleep(CACHE_SETTLE_S)
    written = (
        sorted(p.name for p in cache.rglob("*") if p.is_file())
        if cache.is_dir()
        else []
    )
    assert written == [], (
        f"the started copy made a QML cache ({len(written)} files in {cache}), "
        f"first: {written[:5]}"
    )
    shutil.rmtree(work)


def _resource_root(exe: pathlib.Path) -> pathlib.Path:
    """The folder the program reads its QML from (`program/paths.rs` find_root)."""
    folder = exe.parent
    for _ in range(8):
        if (folder / "qml" / "Main.qml").is_file():
            return folder
        folder = folder.parent
    res = (exe.parent / ".." / "res").resolve()
    assert (res / "qml" / "Main.qml").is_file(), f"no qml/Main.qml for {exe}"
    return res


def _copy_resources(source: pathlib.Path, target: pathlib.Path) -> None:
    """What the program reads from its folder (package_native's data), so the test edits
    a copy and never the batch's own folder."""
    for name in pn.DATA_DIRS:
        if (source / name).is_dir():
            shutil.copytree(source / name, target / name)
    for rel in (*pn.DATA_FILES, *pn.DRIVER_DLLS):
        if (source / rel).is_file():
            (target / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source / rel, target / rel)


def _add_marker(main_qml: pathlib.Path) -> None:
    """One object in the main window's root that writes MARKER to qt.log when made."""
    lines = main_qml.read_text(encoding="utf-8").splitlines(keepends=True)
    root = next(
        i for i, line in enumerate(lines) if re.match(r"^[A-Z]\w*\s*\{\s*$", line)
    )
    lines.insert(
        root + 1,
        f'    QtObject {{ Component.onCompleted: console.warn("{MARKER}") }}\n',
    )
    main_qml.write_text("".join(lines), encoding="utf-8")


@pytest.mark.skipif(
    not _EXE, reason="the lead sets GREMLIN_QMLAOT_EXE at the batch build"
)
def test_live_preview_still_works() -> None:
    exe = pathlib.Path(_EXE or "")
    work = _work("preview")
    res = work / "res"
    _copy_resources(_resource_root(exe), res)
    home = tc.check_home(work / "home")
    home.mkdir(parents=True)
    # Qt's preview client starts the program with its own -qmljsdebugger (local
    # socket, block, the preview service); --qml-debug lets the program hand that to
    # Qt (01 S220).
    command = [
        str(_qt_bin() / "qmlpreview.exe"),
        *tc.build_command(home, exe=exe, args=["--qml-debug=preview"]),
    ]
    env = {k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")}
    env.pop(tc.ctl.ENDPOINT_ENV, None)
    env["GREMLIN_RESOURCE_DIR"] = str(res)
    guard = tc.RealDataGuard().__enter__()
    log = open(home / "program-output.txt", "w", encoding="utf-8", errors="replace")
    tree = proc_tree.popen(
        command,
        cwd=exe.parent,
        env=env,
        stdout=log,
        stderr=log,
        creationflags=0x00000200 if os.name == "nt" else 0,
    )
    proc = tree.process
    qt_log = home / tc.DATA / "logs" / "qt.log"
    with tc.TestCopy(home, proc, log, guard) as copy:
        copy.connect(START_LIMIT_S)
        _wait_for_main_window(copy)
        assert MARKER not in _read(qt_log)
        _add_marker(res / "qml" / "Main.qml")
        shown = _wait_for(lambda: MARKER in _read(qt_log), PREVIEW_LIMIT_S)
        assert proc.poll() is None, (
            "the program or qmlpreview ended after the change: see "
            f"{home / 'program-output.txt'}"
        )
        assert shown, (
            f"live preview did not show the changed Main.qml within {PREVIEW_LIMIT_S}"
            f" s (no {MARKER!r} in {qt_log}; qmlpreview's words in "
            f"{home / 'program-output.txt'})"
        )
    tree.close()
    shutil.rmtree(work)
