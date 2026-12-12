# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-28): removed at J3 (the switch); hybrid-only, whole file

"""Builds the Rust UI module (native/crates/ui, feature `qt`) and puts it where
Python imports it: gremlin/gremlin_ui.pyd (`gremlin.gremlin_ui`, loaded by
gremlin/rust_ui.py). Run it after a Rust UI change, before the app, the tests
or PyInstaller.

    python tools/build_ui.py            # release build (what the installer ships)
    python tools/build_ui.py --debug    # quicker build while working

QMAKE names the Qt to compile against; it must be the version PySide6 runs
(the start-up guard refuses anything else). Default: C:\\Qt\\<PySide6's Qt
version>\\msvc2022_64\\bin\\qmake.exe (tools/qt_fetch.py installs it there).
The module itself always runs on PySide6's Qt DLLs.
"""

from __future__ import annotations

import argparse
import os
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
NATIVE = ROOT / "native"
TARGET = ROOT / "gremlin" / "gremlin_ui.pyd"


def target_dir(env: dict[str, str]) -> pathlib.Path:
    """Cargo's target folder: CARGO_TARGET_DIR when set (a relative one is
    relative to native/, where cargo runs), else native/target."""
    named = env.get("CARGO_TARGET_DIR")
    if not named:
        return NATIVE / "target"
    return NATIVE / pathlib.Path(named)


def default_qmake() -> pathlib.Path:
    from PySide6 import QtCore

    return pathlib.Path(rf"C:\Qt\{QtCore.qVersion()}\msvc2022_64\bin\qmake.exe")


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--debug", action="store_true", help="debug build")
    args = parser.parse_args()

    env = dict(os.environ)
    qmake = pathlib.Path(env.get("QMAKE") or default_qmake())
    if not qmake.is_file():
        print(f"build_ui: qmake not found: {qmake} (set QMAKE)", file=sys.stderr)
        return 2
    env["QMAKE"] = str(qmake)
    env["PYO3_PYTHON"] = sys.executable
    profile = "debug" if args.debug else "release"
    command = ["cargo", "build", "-p", "gremlin_ui", "--features", "qt", "--locked"]
    if not args.debug:
        command.append("--release")
    print("build_ui: " + " ".join(command), flush=True)
    result = subprocess.run(command, cwd=NATIVE, env=env, check=False)
    if result.returncode:
        return result.returncode
    built = target_dir(env) / profile / "gremlin_ui.dll"
    try:
        shutil.copyfile(built, TARGET)
    except PermissionError:
        print(f"build_ui: {TARGET} is in use (close the app)", file=sys.stderr)
        return 3
    print(f"build_ui: {built} -> {TARGET}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
