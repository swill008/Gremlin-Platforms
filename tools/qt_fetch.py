# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Downloads a Qt build from Qt's online repository (no Qt account, no
installer) for compiling the Rust UI module (native/crates/ui, feature `qt`).

    python tools/qt_fetch.py                       # Qt 6.11.2, MSVC 2022 x64, C:\\Qt
    python tools/qt_fetch.py --version 6.11.2 --arch win64_msvc2022_64 --out C:\\Qt
    python tools/qt_fetch.py --out C:\\Qt --addons-only --addons qtimageformats

The Qt version must be the one PySide6 runs (`python -c "from PySide6 import
QtCore; print(QtCore.qVersion())"`); the start-up guard refuses anything else.
aqtinstall 3.3 cannot read Qt 6.11's repository layout, so this reads it
directly: the per-compiler folder
`<host>/desktop/qt6_<ver>/qt6_<ver>_<compiler>/Updates.xml`, each package's
archives, a SHA-1 check per archive against the repository's `.sha1` file,
then 7-Zip extraction into `<out>/<version>/<compiler>` (the archives hold
bin/, lib/ at their root) and a
`bin/qt.conf` so qmake finds its own folder. Prints the qmake path last.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import pathlib
import shutil
import subprocess
import sys
import urllib.request
import xml.etree.ElementTree as ET

REPOSITORY = "https://download.qt.io/online/qtsdkrepository"
# Add-ons besides the base package (qtbase, qtdeclarative and the rest).
DEFAULT_ADDONS = ["qtcharts", "qtspeech", "qtshadertools", "qtscxml", "qtimageformats"]


def get(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=120) as reply:  # noqa: S310 (https only)
        return reply.read()


def extract(archive: pathlib.Path, out: pathlib.Path) -> None:
    """7-Zip extraction: py7zr when installed, else 7z on PATH, else the
    Windows tar (libarchive reads 7z)."""
    out.mkdir(parents=True, exist_ok=True)
    try:
        import py7zr  # pyright: ignore[reportMissingImports]
    except ImportError:
        seven = shutil.which("7z") or shutil.which("7z.exe")
        if seven is not None:
            subprocess.run([seven, "x", "-y", f"-o{out}", str(archive)], check=True,
                           stdout=subprocess.DEVNULL)
            return
        windows = pathlib.Path(os.environ.get("SystemRoot", r"C:\Windows"))
        tar = windows / "System32" / "tar.exe"
        if not tar.is_file():
            sys.exit("qt_fetch: need py7zr, 7z on PATH or the Windows tar")
        subprocess.run([str(tar), "-xf", str(archive), "-C", str(out)], check=True)
        return
    with py7zr.SevenZipFile(archive) as z:
        z.extractall(out)


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--version", default="6.11.2", help="Qt version, e.g. 6.11.2")
    parser.add_argument("--arch", default="win64_msvc2022_64",
                        help="package arch, e.g. win64_msvc2022_64")
    parser.add_argument("--host", default="windows_x86", help="repository host folder")
    parser.add_argument("--out", default=r"C:\Qt", help="folder Qt goes under")
    parser.add_argument("--addons", nargs="*", default=DEFAULT_ADDONS,
                        help="add-on packages besides the base")
    parser.add_argument("--force", action="store_true",
                        help="download even when qmake is already there")
    parser.add_argument("--addons-only", action="store_true",
                        help="fetch only the named add-ons into an installed Qt "
                             "(no base package; qmake must already be there)")
    args = parser.parse_args()

    compact = args.version.replace(".", "")          # 6.11.2 -> 6112
    compiler = args.arch.split("_", 1)[1]            # win64_msvc2022_64 -> msvc2022_64
    base = f"{REPOSITORY}/{args.host}/desktop/qt6_{compact}/qt6_{compact}_{compiler}/"
    out = pathlib.Path(args.out)
    qt = out / args.version / compiler
    qmake = qt / "bin" / "qmake.exe"
    if args.addons_only and not qmake.is_file():
        print(f"qt_fetch: --addons-only needs the base Qt installed first: {qmake}",
              file=sys.stderr)
        return 1
    if qmake.is_file() and not args.force and not args.addons_only:
        print(f"qt_fetch: already there: {qmake}")
        print(qmake)
        return 0

    root = ET.fromstring(get(base + "Updates.xml"))
    packages = {p.findtext("Name"): p for p in root.iter("PackageUpdate")}
    prefix = f"qt.qt6.{compact}"
    wanted = [] if args.addons_only else [f"{prefix}.{args.arch}"]
    wanted += [f"{prefix}.addons.{addon}.{args.arch}" for addon in args.addons]
    downloads = out / "_downloads"
    downloads.mkdir(parents=True, exist_ok=True)
    for name in wanted:
        package = packages.get(name)
        if package is None:
            # The base package must be there; an add-on that this Qt version
            # doesn't publish under that name is skipped (not needed to build).
            if ".addons." not in name:
                print(f"qt_fetch: not in the repository: {name}", file=sys.stderr)
                return 1
            print(f"qt_fetch: skipped, not in the repository: {name}", file=sys.stderr)
            continue
        version = package.findtext("Version") or ""
        archives = (package.findtext("DownloadableArchives") or "").split(",")
        for archive in filter(None, (a.strip() for a in archives)):
            url = f"{base}{name}/{version}{archive}"
            data = get(url)
            expected = get(url + ".sha1").decode().split()[0].strip().lower()
            actual = hashlib.sha1(data).hexdigest()  # noqa: S324 (the repository's check)
            if actual != expected:
                print(f"qt_fetch: SHA-1 mismatch: {url}", file=sys.stderr)
                return 1
            print(f"qt_fetch: {name} {archive} {len(data) // 1024} KB, SHA-1 ok",
                  flush=True)
            target = downloads / f"{version}{archive}"
            target.write_bytes(data)
            # Qt 6.11's archives hold bin/, lib/ ... at their root: they unpack
            # into <out>/<version>/<compiler>, not into <out>.
            extract(target, qt)
    if not qmake.is_file():
        print(f"qt_fetch: qmake missing after extraction: {qmake}", file=sys.stderr)
        return 1
    (qt / "bin" / "qt.conf").write_text("[Paths]\nPrefix=..\n", encoding="ascii")
    print(qmake)
    return 0


if __name__ == "__main__":
    sys.exit(main())
