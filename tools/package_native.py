# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds the phase-2 program folder (run by the CI job `package` and by release-exe.yml).

    python tools/package_native.py --out build/package          # everything
    python tools/package_native.py --out build/package --skip-cargo --skip-qt

Steps (claude/plans/rust-port-packaging.md section 2, decisions 1a, 4a, 5a):
1. One `cargo build --release --locked` in native/ of the four programs
   (gremlin_app and gremlin_input_tester with `--features qt`, QMAKE from
   --qt-dir; gremlin_helper; gremlin_ctl). The program is the Rust exe itself: no
   Python extension module, no PyInstaller folder.
2. Copy the exes under their installed names (flat layout, decision 1a), keep
   the .pdb files beside the cargo output (--pdb-dir copies them out; they are
   never installed).
3. Deploy Qt with windeployqt from --qt-dir (Qt DLLs beside the exes,
   plugins in qt/plugins, QML modules in qt/qml, a qt.conf naming both), then
   trim to tools/package/qt_keep.txt. tools/qt_fetch.py installs that Qt when
   it is missing (--fetch-qt).
4. Copy the program's data, driver DLLs and licences (loose QML, decision 3a), and the
   shipped plugins: plugins/<id>/ from the repository plus each plugin's DLL from
   cargo's output (copy_plugin_dlls; the example and the Elite plugin, 15-plugins S12).
5. Unpack the pinned Python embeddable package (size and SHA-256 checked the
   way tools/fetch_drivers.py pins downloads), keep python313.dll, the
   allow-listed standard library in python313.zip, the allow-listed .pyd
   files in DLLs/ (tools/package/python_stdlib.txt), and write python313._pth
   (the lines named in required_files.txt).
6. Write program-files.txt (every top-level name the program owns) and check
   the folder (check_folder): tools/package/required_files.txt, the ._pth, the
   Python and Qt allow-lists, no second Qt (RP-SPIKE), the PE facts of the exes
   (windowed subsystem, resources, toolset not newer than the bundled runtime). The
   same check runs
   on a built folder from test/unit/test_package_manifest.py.

Facts behind the Python layout: claude/audits/2026-12-11-rust-port-study/I-SPIKE.md.
"""

from __future__ import annotations

import argparse
import hashlib
import json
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
# against the download on 2026-12-11 and again on 2026-12-12 (size 11,009,825).
# Must match the Python PyO3 builds against (PYO3_PYTHON): the exe links
# python313.dll by name.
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
# Linked against Qt (cargo `qt` feature); windeployqt reads their imports from the
# installed copies.
QT_TARGETS = ("gremlin_platforms.exe", "Gremlin Input Tester.exe")
# Packages built with `--features <package>/qt`.
QT_PACKAGES = ("gremlin_app", "gremlin_input_tester")
# Every package whose exe is shipped (BINARIES), by cargo package name.
PACKAGES = ("gremlin_app", "gremlin_input_tester", "gremlin_helper", "gremlin_ctl")
# The two programs with windows (no console); gremlin-ctl and the helper stay console
# or elevated-console programs. PE subsystem values: 2 = GUI, 3 = console.
GUI_EXES = ("gremlin_platforms.exe", "Gremlin Input Tester.exe")
SUBSYSTEM_GUI, SUBSYSTEM_CONSOLE = 2, 3
# The Visual C++ runtime setup installs (installer/gremlin_platforms.iss
# RuntimeBundled 14.52.37025): its toolset minor. No file of ours may be linked by a
# newer toolset (MinorLinkerVersion in the PE header is the toolset's minor).
REDIST_TOOLSET = (14, 52)

# Longest packaged path (relative, with backslashes) plus a typical install prefix must
# stay under this many characters: the old 260-character path limit (MAX_PATH) still
# bites Inno Setup, Explorer and tools that don't opt in to long paths.
INSTALL_PREFIX = "C:\\Program Files\\Gremlin Platforms\\"
MAX_INSTALLED_PATH = 240

# action_plugins: the action editors' QML, JS and SVG, read from <root>/action_plugins
# at run time (app/src/shell/program.rs "core_plugins" path); no Python file is used
# from it.
# plugins: the program plugins that ship with the program (one folder each: plugin.json,
# ui/, data/; their DLLs are added by copy_plugin_dlls), read from <root>/plugins at run
# time.
DATA_DIRS = (
    "gfx",
    "qml",
    "theme",
    "action_plugins",
    "plugins",
    "licenses",
    "release-notes",
)
DATA_FILES = ("device_db.json", "version.json")
# Loaded by full path (libloading); no root copies (those existed for PATH lookup).
DRIVER_DLLS = ("dill/dill.dll", "vjoy/vJoyInterface.dll", "vigem/ViGEmClient.dll")

# Shipped program plugins (15-plugins S1, S12; decision 5a: the example ships in the
# install, off). plugin id -> (cargo package, DLL file name). The DLL is the cargo
# output name and is copied into plugins/<id>/ under the same name; plugin.json "dll"
# names it. The plugins/<id>/ folders themselves come from DATA_DIRS.
PLUGIN_DLLS: dict[str, tuple[str, str]] = {
    "example": ("gremlin_plugin_example", "gremlin_plugin_example.dll"),
    "elite-dangerous": ("gremlin_plugin_elite", "elite_dangerous.dll"),
}
PLUGIN_PACKAGES = tuple(package for package, _ in PLUGIN_DLLS.values())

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


def cargo_command() -> list[str]:
    """The one build of the four shipped programs (Qt side on where they have it)."""
    packages = [arg for p in (*PACKAGES, *PLUGIN_PACKAGES) for arg in ("-p", p)]
    features = ",".join(f"{p}/qt" for p in QT_PACKAGES)
    return [
        "cargo",
        "build",
        "--release",
        "--locked",
        *packages,
        "--features",
        features,
    ]


def cargo_build(qt_dir: Path) -> Path:
    env = dict(os.environ)
    env.setdefault("PYO3_PYTHON", sys.executable)
    env["QMAKE"] = str(qt_dir / "bin" / "qmake.exe")
    target = Path(env.get("CARGO_TARGET_DIR") or NATIVE / "target")
    run(cargo_command(), NATIVE, env)
    return target / "release"


def copy_binaries(release: Path, out: Path) -> None:
    for built, installed in BINARIES.items():
        shutil.copy2(release / built, out / installed)


def copy_plugin_dlls(release: Path, out: Path) -> None:
    """Each shipped plugin's DLL, from cargo's output into its own folder."""
    for plugin_id, (_package, dll) in PLUGIN_DLLS.items():
        folder = out / "plugins" / plugin_id
        folder.mkdir(parents=True, exist_ok=True)
        shutil.copy2(release / dll, folder / dll)


def plugin_problems(out: Path) -> list[str]:
    """Each folder in plugins/ has a plugin.json that names its own id and a DLL that is
    there (the Plugins window reads exactly this; a missing DLL shows as failed)."""
    problems: list[str] = []
    root = out / "plugins"
    if not root.is_dir():
        return problems
    for folder in sorted(p for p in root.iterdir() if p.is_dir()):
        manifest = folder / "plugin.json"
        try:
            data = json.loads(manifest.read_text(encoding="utf-8"))
        except (OSError, ValueError) as e:
            problems.append(f"plugins/{folder.name}: no readable plugin.json ({e})")
            continue
        if data.get("id") != folder.name:
            problems.append(
                f"plugins/{folder.name}: plugin.json id is {data.get('id')!r}"
            )
        dll = data.get("dll")
        if not isinstance(dll, str) or not (folder / dll).is_file():
            problems.append(f"plugins/{folder.name}: dll {dll!r} is missing")
        qml = data.get("qml")
        if not isinstance(qml, str) or not (folder / qml).is_file():
            problems.append(f"plugins/{folder.name}: qml {qml!r} is missing")
    return problems


def copy_pdb(release: Path, pdb_dir: Path) -> list[str]:
    """The exes' .pdb files, kept apart from the folder (never installed)."""
    pdb_dir.mkdir(parents=True, exist_ok=True)
    kept = []
    for built in BINARIES:
        pdb = release / (built.removesuffix(".exe").replace("-", "_") + ".pdb")
        if pdb.is_file():
            shutil.copy2(pdb, pdb_dir / pdb.name)
            kept.append(pdb.name)
    return kept


def deploy_qt(qt_dir: Path, out: Path, fetch: bool) -> None:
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
        target = out / name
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
    # windeployqt skips the offscreen platform plugin (the packaged tests run with
    # QT_QPA_PLATFORM=offscreen) and may skip the qtimageformats plugins (WebP, TIFF,
    # WBMP, ICNS, TGA) and the QML debug server's 12 qmltooling plugins (01 S220: every
    # install has them): copy in every plugin DLL required_files.txt names that is
    # still missing (the folders are kept by trim_qt).
    for rel in required():
        if not (rel.startswith("qt/plugins/") and rel.endswith(".dll")):
            continue
        packed = out / rel
        if packed.is_file():
            continue
        source = qt_dir / rel.removeprefix("qt/")
        if not source.is_file():
            raise RuntimeError(
                f"{source} not found (the Qt install lacks it; "
                "imageformats plugins come from the qtimageformats add-on: --fetch-qt)"
            )
        packed.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, packed)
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


@dataclass(frozen=True)
class PeInfo:
    """The few PE header facts the folder check reads."""

    subsystem: int
    linker: tuple[int, int]
    sections: tuple[str, ...]


def read_pe(path: Path) -> PeInfo | None:
    """Subsystem, linker (toolset) version and section names of a PE file; None when
    the file is not a PE image (the tests' stand-in files)."""
    with path.open("rb") as f:
        head = f.read(64)
        if len(head) < 64 or head[:2] != b"MZ":
            return None
        f.seek(int.from_bytes(head[60:64], "little"))
        sig = f.read(24)
        if len(sig) < 24 or sig[:4] != b"PE\0\0":
            return None
        count = int.from_bytes(sig[6:8], "little")
        opt_size = int.from_bytes(sig[20:22], "little")
        opt = f.read(opt_size)
        table = f.read(40 * count)
    if len(opt) < 70 or len(table) < 40 * count:
        return None
    names = tuple(
        table[i * 40 : i * 40 + 8].rstrip(b"\0").decode("ascii", "replace")
        for i in range(count)
    )
    # Optional header: MajorLinkerVersion/MinorLinkerVersion at 2/3, Subsystem at 68.
    return PeInfo(int.from_bytes(opt[68:70], "little"), (opt[2], opt[3]), names)


def pe_problems(out: Path) -> list[str]:
    """Problems found in the executables and DLLs that are real PE files: the subsystem
    of each exe (windows for the programs, console for gremlin-ctl), an icon and version
    resource (.rsrc section), and no file linked by a newer Visual C++ toolset than the
    runtime setup installs."""
    problems: list[str] = []
    for installed in BINARIES.values():
        path = out / installed
        info = read_pe(path) if path.is_file() else None
        if info is None:
            continue
        want = SUBSYSTEM_GUI if installed in GUI_EXES else SUBSYSTEM_CONSOLE
        if installed != "Gremlin Device Helper.exe" and info.subsystem != want:
            problems.append(f"{installed}: subsystem {info.subsystem}, want {want}")
        if ".rsrc" not in info.sections:
            problems.append(f"{installed}: no resource section (icon, version)")
    for path in sorted(out.rglob("*")):
        if not path.is_file() or path.suffix.lower() not in (".exe", ".dll"):
            continue
        info = read_pe(path)
        if info is not None and info.linker[0] == REDIST_TOOLSET[0]:
            if info.linker > REDIST_TOOLSET:
                rel = path.relative_to(out).as_posix()
                problems.append(
                    f"{rel}: linked by toolset {info.linker[0]}.{info.linker[1]}, "
                    f"newer than the bundled runtime "
                    f"{REDIST_TOOLSET[0]}.{REDIST_TOOLSET[1]}"
                )
    return problems


def too_long(rels: list[str]) -> list[str]:
    """The relative paths (backslashes) whose path under INSTALL_PREFIX is
    MAX_INSTALLED_PATH characters or more, as problem lines."""
    return [
        f"{rel}: installed path is {len(INSTALL_PREFIX + rel)} characters, limit "
        f"{MAX_INSTALLED_PATH - 1}"
        for rel in rels
        if len(INSTALL_PREFIX + rel) >= MAX_INSTALLED_PATH
    ]


def long_paths(out: Path) -> list[str]:
    """Every packaged file of the folder checked with too_long."""
    return too_long(
        [
            str(p.relative_to(out)).replace("/", "\\")
            for p in out.rglob("*")
            if p.is_file()
        ]
    )


def check_folder(
    out: Path, *, skip_qt: bool = False, full_stdlib: bool = False
) -> list[str]:
    """Everything wrong with a finished folder (empty list = good).

    Used by main() and by test/unit/test_package_manifest.py, on a fake tree and on a
    real build. Checks: required_files.txt, python313._pth, python313.zip and DLLs/
    against python_stdlib.txt, Qt plugins and QML against qt_keep.txt, one set of Qt
    DLLs (no PySide6, no Qt DLL outside the root), no installed path of 240 characters
    or more (INSTALL_PREFIX + path), program-files.txt.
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
    problems += plugin_problems(out)
    problems += pe_problems(out)
    problems += long_paths(out)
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
    parser.add_argument(
        "--pdb-dir",
        type=Path,
        help="copy the .pdb files of the exes here (never installed)",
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
    if args.pdb_dir:
        log(f"{len(copy_pdb(release, args.pdb_dir))} .pdb files kept in {args.pdb_dir}")
    if not args.skip_qt:
        deploy_qt(args.qt_dir, out, args.fetch_qt)
    copy_data(out)
    copy_plugin_dlls(release, out)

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
