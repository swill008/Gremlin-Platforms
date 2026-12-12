# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds the phase-2 program folder (stage I; not yet wired into CI).

    python tools/package_native.py --out build/package          # everything
    python tools/package_native.py --out build/package --skip-cargo --skip-qt

Steps (claude/plans/rust-port-packaging.md section 2, decisions 1a, 4a, 5a):
1. `cargo build --release --locked --workspace` in native/, then the Qt-side
   packages (`-p gremlin_ui` and `-p gremlin_input_tester`, `--features qt`,
   QMAKE from --qt-dir).
2. Copy the exes under their installed names (flat layout, decision 1a) and the
   Rust UI extension (cargo's gremlin_ui.dll) as gremlin_ui.pyd.
3. Deploy Qt with windeployqt from --qt-dir (Qt DLLs beside the exes,
   plugins in qt/plugins, QML modules in qt/qml, a qt.conf naming both), then
   trim to tools/package/qt_keep.txt. tools/qt_fetch.py installs that Qt when
   it is missing (--fetch-qt).
4. Copy the program's data, driver DLLs and licences (loose QML, decision 3a).
5. Unpack the pinned Python embeddable package (size and SHA-256 checked the
   way tools/fetch_drivers.py pins downloads), keep python313.dll, the
   allow-listed standard library in python313.zip, the allow-listed .pyd
   files in DLLs/ (tools/package/python_stdlib.txt), and write python313._pth
   (the lines named in required_files.txt).
6. Write program-files.txt (every top-level name the program owns) and check
   the folder (check_folder): tools/package/required_files.txt, the ._pth, the
   Python and Qt allow-lists, and no second Qt (RP-SPIKE). The same check runs
   on a built folder from test/unit/test_package_manifest.py.

Facts behind the Python layout: claude/audits/2026-12-11-rust-port-study/I-SPIKE.md.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import urllib.request
import zipfile
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NATIVE = ROOT / "native"
TIMEOUT = 30.0  # seconds, per connection and per read
CHUNK = 1 << 16
QT_VERSION = "6.11.2"
DEFAULT_QT_DIR = Path(rf"C:\Qt\{QT_VERSION}\msvc2022_64")


@dataclass(frozen=True)
class PythonPin:
    version: str
    url: str
    size: int
    sha256: str


# python.org's published hash (api/v2/downloads/release_file, release 1117), checked
# against the download on 2026-12-11. Must match the Python PyO3 builds against
# (PYO3_PYTHON): the exe links python313.dll by name.
PYTHON = PythonPin(
    "3.13.15",
    "https://www.python.org/ftp/python/3.13.15/python-3.13.15-embed-amd64.zip",
    11_009_825,
    "d1f04d990aee1253d8569e8e5104e30fa9f5fa830899f14843448872d936a2cf",
)
PY_TAG = "python313"

# cargo output name -> installed name (flat layout).
BINARIES: dict[str, str] = {
    "gremlin_app.exe": "gremlin_platforms.exe",
    "gremlin_device_helper.exe": "Gremlin Device Helper.exe",
    "gremlin-ctl.exe": "gremlin-ctl.exe",
    "gremlin_input_tester.exe": "Gremlin Input Tester.exe",
}
# cargo's cdylib -> the Python extension module name (PyInit_gremlin_ui).
UI_EXTENSION = ("gremlin_ui.dll", "gremlin_ui.pyd")
# Linked against Qt (cargo `qt` feature); windeployqt reads their imports. The
# extension is deployed from cargo's DLL name (windeployqt takes DLLs and exes,
# not .pyd), the tester from its installed name.
QT_TARGETS = ("gremlin_ui.dll", "Gremlin Input Tester.exe")
# Packages built a second time with `--features qt`.
QT_PACKAGES = ("gremlin_ui", "gremlin_input_tester")

DATA_DIRS = ("gfx", "qml", "theme", "licenses", "release-notes")
DATA_FILES = ("device_db.json", "version.json")
# Loaded by full path (libloading); no root copies (those existed for PATH lookup).
DRIVER_DLLS = ("dill/dill.dll", "vjoy/vJoyInterface.dll", "vigem/ViGEmClient.dll")

LISTS = ROOT / "tools" / "package"


def read_list(name: str) -> list[list[str]]:
    """Lines of tools/package/<name>, comments stripped, split on spaces (names may hold
    a space only in required_files.txt, which keeps the rest of the line whole)."""
    rows: list[list[str]] = []
    for line in (LISTS / name).read_text(encoding="utf-8").splitlines():
        text = line.split("#", 1)[0].strip()
        if text:
            rows.append(
                text.split(None, 1) if name == "required_files.txt" else text.split()
            )
    return rows


def stdlib_allow() -> frozenset[str]:
    """Top-level names kept in python313.zip (python_stdlib.txt)."""
    return frozenset(r[0] for r in read_list("python_stdlib.txt") if r[0] != "pyd")


def pyd_allow() -> dict[str, tuple[str, ...]]:
    """Extension modules kept in DLLs/ and the DLLs they load (python_stdlib.txt)."""
    return {r[1]: tuple(r[2:]) for r in read_list("python_stdlib.txt") if r[0] == "pyd"}


def python_dll_files() -> frozenset[str]:
    """File names DLLs/ may hold: the allow-listed .pyd files and their DLLs."""
    pyds = pyd_allow()
    return frozenset(f"{stem}.pyd" for stem in pyds) | frozenset(
        d for deps in pyds.values() for d in deps
    )


def qt_keep(kind: str) -> frozenset[str]:
    """Names of one kind ("plugin" or "qml") in qt_keep.txt."""
    return frozenset(r[1] for r in read_list("qt_keep.txt") if r[0] == kind)


def required() -> list[str]:
    """Paths the finished folder must contain (required_files.txt)."""
    return [r[1] for r in read_list("required_files.txt") if r[0] != "pth"]


def pth_lines() -> list[str]:
    """The lines python313._pth must hold (required_files.txt)."""
    return [r[1] for r in read_list("required_files.txt") if r[0] == "pth"]


def log(message: str) -> None:
    print(f"package_native: {message}", flush=True)


def run(command: list[str], cwd: Path, env: dict[str, str] | None = None) -> None:
    log(" ".join(command))
    subprocess.run(command, cwd=cwd, env=env, check=True)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(CHUNK), b""):
            digest.update(block)
    return digest.hexdigest()


def matches(path: Path, pin: PythonPin) -> bool:
    return (
        path.is_file()
        and path.stat().st_size == pin.size
        and sha256(path) == pin.sha256
    )


def fetch_python(cache: Path, pin: PythonPin = PYTHON) -> Path:
    """The pinned embeddable zip in `cache`; downloaded once, kept if it matches."""
    cache.mkdir(parents=True, exist_ok=True)
    target = cache / pin.url.rsplit("/", 1)[1]
    if matches(target, pin):
        return target
    part = target.with_suffix(target.suffix + ".part")
    log(f"downloading {pin.url}")
    try:
        with (
            urllib.request.urlopen(pin.url, timeout=TIMEOUT) as reply,
            part.open("wb") as out,
        ):  # noqa: S310 (pinned https)
            shutil.copyfileobj(reply, out, CHUNK)
        if not matches(part, pin):
            raise RuntimeError(f"{part.name}: size or SHA-256 differs from the pin")
        part.replace(target)
    finally:
        part.unlink(missing_ok=True)
    return target


def stdlib_top(name: str) -> str:
    """Top-level module name of a python313.zip entry (`json/decoder.pyc` -> `json`)."""
    first = name.split("/", 1)[0]
    return first.removesuffix(".pyc")


def unpack_python(embed_zip: Path, out: Path, full_stdlib: bool = False) -> None:
    """Python beside the exes: the DLL, the trimmed stdlib zip, DLLs/ and the ._pth."""
    dlls = out / "DLLs"
    dlls.mkdir(parents=True, exist_ok=True)
    stdlib_keep = stdlib_allow()
    allowed = python_dll_files()
    # Not needed by an embedding exe: the launchers, the stable-ABI forwarder, and the
    # C runtime (setup installs the Visual C++ runtime).
    never = {
        "python.exe",
        "pythonw.exe",
        "python3.dll",
        f"{PY_TAG}.dll",
        "vcruntime140.dll",
        "vcruntime140_1.dll",
    }
    with zipfile.ZipFile(embed_zip) as embed:
        (out / f"{PY_TAG}.dll").write_bytes(embed.read(f"{PY_TAG}.dll"))
        for name in sorted(embed.namelist()):
            ext = os.path.splitext(name)[1]
            if ext not in (".pyd", ".dll") or name in never:
                continue
            if full_stdlib or name in allowed:
                (dlls / name).write_bytes(embed.read(name))
        stdlib = out / f"{PY_TAG}.zip"
        tmp = out / f"{PY_TAG}.zip.inner"
        tmp.write_bytes(embed.read(f"{PY_TAG}.zip"))
    try:
        with (
            zipfile.ZipFile(tmp) as src,
            zipfile.ZipFile(stdlib, "w", zipfile.ZIP_DEFLATED) as dst,
        ):
            for info in src.infolist():
                if full_stdlib or stdlib_top(info.filename) in stdlib_keep:
                    dst.writestr(info, src.read(info.filename))
    finally:
        tmp.unlink(missing_ok=True)
    # Paths relative to the ._pth; no "import site"; the exe folder is not listed
    # (the host's isolate_sys_path keeps only the zip and <prefix>/DLLs anyway).
    (out / f"{PY_TAG}._pth").write_text("\n".join(pth_lines()) + "\n", encoding="ascii")


def cargo_build(qt_dir: Path) -> Path:
    env = dict(os.environ)
    env.setdefault("PYO3_PYTHON", sys.executable)
    env["QMAKE"] = str(qt_dir / "bin" / "qmake.exe")
    target = Path(env.get("CARGO_TARGET_DIR") or NATIVE / "target")
    run(["cargo", "build", "--release", "--locked", "--workspace"], NATIVE, env)
    for package in QT_PACKAGES:
        run(
            ["cargo", "build", "--release", "--locked", "-p", package]
            + ["--features", "qt"],
            NATIVE,
            env,
        )
    return target / "release"


def copy_binaries(release: Path, out: Path) -> None:
    for built, installed in BINARIES.items():
        shutil.copy2(release / built, out / installed)
    built, installed = UI_EXTENSION
    shutil.copy2(release / built, out / installed)


def deploy_qt(qt_dir: Path, release: Path, out: Path, fetch: bool) -> None:
    windeployqt = qt_dir / "bin" / "windeployqt.exe"
    if not windeployqt.is_file():
        if not fetch:
            raise RuntimeError(
                f"{windeployqt} not found (install Qt {QT_VERSION}: --fetch-qt)"
            )
        run(
            [
                sys.executable,
                str(ROOT / "tools" / "qt_fetch.py"),
                "--version",
                QT_VERSION,
                "--out",
                str(qt_dir.parent.parent),
            ],
            ROOT,
        )
    for name in QT_TARGETS:
        target = release / name if name.endswith(".dll") else out / name
        run(
            [
                str(windeployqt),
                "--release",
                "--dir",
                str(out),  # every Qt DLL beside the exes, whichever target is read
                "--qmldir",
                str(ROOT / "qml"),
                "--plugindir",
                str(out / "qt" / "plugins"),
                "--qml-deploy-dir",
                str(out / "qt" / "qml"),
                "--no-translations",
                "--no-compiler-runtime",
                "--no-system-d3d-compiler",
                "--no-system-dxc-compiler",
                "--no-opengl-sw",
                "--no-ffmpeg",
                str(target),
            ],
            ROOT,
        )
    # windeployqt skips the offscreen platform plugin; the packaged tests run with
    # QT_QPA_PLATFORM=offscreen, so copy it in (its folder is kept by trim_qt).
    offscreen = qt_dir / "plugins" / "platforms" / "qoffscreen.dll"
    packed = out / "qt" / "plugins" / "platforms" / "qoffscreen.dll"
    if not packed.is_file():
        if not offscreen.is_file():
            raise RuntimeError(f"{offscreen} not found (the Qt install lacks it)")
        packed.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(offscreen, packed)
    trim_qt(out)
    write_qt_conf(out)


def write_qt_conf(out: Path) -> None:
    (out / "qt.conf").write_text(
        "[Paths]\nPlugins = qt/plugins\nQmlImports = qt/qml\n", encoding="ascii"
    )


def trim_qt(out: Path) -> None:
    """Delete what windeployqt put out and tools/package/qt_keep.txt doesn't name."""
    for sub, kind, dotted in (("plugins", "plugin", False), ("qml", "qml", True)):
        keep = qt_keep(kind)
        base = out / "qt" / sub
        if dotted:  # modules sit at depth 1 to 4: QtQuick/Controls/Universal/impl
            folders = sorted(
                (q.parent for q in base.rglob("qmldir")), key=lambda p: -len(p.parts)
            )
            for folder in folders:
                module = ".".join(folder.relative_to(base).parts)
                if module not in keep and folder.exists():
                    shutil.rmtree(folder)
        else:
            for folder in base.iterdir():
                if folder.name not in keep:
                    shutil.rmtree(folder)


def copy_data(out: Path, root: Path = ROOT, native: Path = NATIVE) -> None:
    for name in DATA_DIRS:
        shutil.copytree(root / name, out / name, dirs_exist_ok=True)
    for name in DATA_FILES:
        shutil.copy2(root / name, out / name)
    for rel in DRIVER_DLLS:
        (out / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(root / rel, out / rel)
    rust = out / "licenses" / "rust"
    rust.mkdir(parents=True, exist_ok=True)
    for text in (native / "licenses").glob("*.txt"):
        shutil.copy2(text, rust / text.name)


def write_program_files(out: Path) -> list[str]:
    """Every top-level file and folder the program owns, for setup's move-aside."""
    names = sorted(p.name for p in out.iterdir() if p.name != "program-files.txt")
    (out / "program-files.txt").write_text("\n".join(names) + "\n", encoding="utf-8")
    return names


def missing(out: Path) -> list[str]:
    return [rel for rel in required() if not (out / rel).exists()]


def qt_names(out: Path, kind: str) -> set[str]:
    """Plugin folders or QML module names actually present under qt/."""
    if kind == "plugin":
        base = out / "qt" / "plugins"
        return {p.name for p in base.iterdir()} if base.is_dir() else set()
    base = out / "qt" / "qml"
    return {".".join(q.parent.relative_to(base).parts) for q in base.rglob("qmldir")}


def check_folder(
    out: Path, *, skip_qt: bool = False, full_stdlib: bool = False
) -> list[str]:
    """Everything wrong with a finished folder (empty list = good).

    Used by main() and by test/unit/test_package_manifest.py, on a fake tree and on a
    real build. Checks: required_files.txt, python313._pth, python313.zip and DLLs/
    against python_stdlib.txt, Qt plugins and QML against qt_keep.txt, one set of Qt
    DLLs (no PySide6, no Qt DLL outside the root), program-files.txt.
    """
    problems = [
        f"missing: {rel}"
        for rel in missing(out)
        if not (skip_qt and (rel == "qt.conf" or rel == "qt" or rel.startswith("qt/")))
    ]
    pth = out / f"{PY_TAG}._pth"
    if pth.is_file():
        lines = pth.read_text(encoding="ascii").splitlines()
        if lines != pth_lines():
            problems.append(f"{pth.name} is {lines}, want {pth_lines()}")
    stdlib = out / f"{PY_TAG}.zip"
    if stdlib.is_file() and zipfile.is_zipfile(stdlib) and not full_stdlib:
        with zipfile.ZipFile(stdlib) as z:
            extra = {stdlib_top(n) for n in z.namelist()} - stdlib_allow()
        if extra:
            problems.append(
                f"{stdlib.name} holds names not in python_stdlib.txt: {sorted(extra)}"
            )
    elif stdlib.is_file() and not zipfile.is_zipfile(stdlib):
        problems.append(f"{stdlib.name} is not a zip file")
    dlls = out / "DLLs"
    if dlls.is_dir() and not full_stdlib:
        extra = {p.name for p in dlls.iterdir()} - python_dll_files()
        if extra:
            problems.append(
                f"DLLs/ holds files not in python_stdlib.txt: {sorted(extra)}"
            )
    if not skip_qt:
        for kind in ("plugin", "qml"):
            extra = qt_names(out, kind) - qt_keep(kind)
            if extra:
                problems.append(f"qt {kind} not in qt_keep.txt: {sorted(extra)}")
    # RP-SPIKE: one process, one set of Qt DLLs. No PySide6/shiboken, no Qt DLL
    # outside the root, no PyInstaller folder.
    for banned in ("PySide6", "_internal"):
        if (out / banned).exists():
            problems.append(f"{banned} must not be in the folder")
    for path in out.rglob("*"):
        if not path.is_file() or path.suffix.lower() not in (".dll", ".pyd"):
            continue
        rel = path.relative_to(out)
        name = path.name.lower()
        if name.startswith(("shiboken6", "pyside6")):
            problems.append(f"{rel.as_posix()}: PySide6 file")
        elif name.startswith("qt6") and len(rel.parts) > 1:
            problems.append(f"{rel.as_posix()}: a second Qt DLL")
    listed = out / "program-files.txt"
    if listed.is_file():
        names = sorted(p.name for p in out.iterdir() if p.name != listed.name)
        if listed.read_text(encoding="utf-8").splitlines() != names:
            problems.append("program-files.txt does not match the top-level names")
    else:
        problems.append("missing: program-files.txt")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument(
        "--out", type=Path, required=True, help="output folder (emptied first)"
    )
    parser.add_argument("--qt-dir", type=Path, default=DEFAULT_QT_DIR)
    parser.add_argument(
        "--fetch-qt", action="store_true", help="run qt_fetch.py when Qt is missing"
    )
    parser.add_argument(
        "--python-cache", type=Path, default=ROOT / "build" / "python-embed"
    )
    parser.add_argument(
        "--python-zip", type=Path, help="use this embeddable zip (still hash-checked)"
    )
    parser.add_argument(
        "--release-dir", type=Path, help="cargo's release folder (with --skip-cargo)"
    )
    parser.add_argument("--skip-cargo", action="store_true")
    parser.add_argument("--skip-qt", action="store_true")
    parser.add_argument(
        "--full-stdlib", action="store_true", help="no stdlib trimming (plan Choice 4b)"
    )
    args = parser.parse_args(argv)

    out: Path = args.out.resolve()
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)

    if args.skip_cargo:
        release = args.release_dir or NATIVE / "target" / "release"
    else:
        release = cargo_build(args.qt_dir)
    copy_binaries(release, out)
    if not args.skip_qt:
        deploy_qt(args.qt_dir, release, out, args.fetch_qt)
    copy_data(out)

    embed = args.python_zip or fetch_python(args.python_cache)
    if not matches(embed, PYTHON):
        log(f"{embed}: size or SHA-256 differs from the pin")
        return 1
    unpack_python(embed, out, args.full_stdlib)

    names = write_program_files(out)
    log(f"{len(names)} top-level names in program-files.txt")
    problems = check_folder(out, skip_qt=args.skip_qt, full_stdlib=args.full_stdlib)
    if problems:
        for problem in problems:
            log(problem)
        return 1
    log(f"done: {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
