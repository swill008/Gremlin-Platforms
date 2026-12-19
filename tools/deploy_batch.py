# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Make the program folder and the resources folder for one batch build.

    python tools/deploy_batch.py --target-dir <cargo release folder> \
        --out <app folder> --res <resources folder> --repo <repo>

Copies the four programs and their .pdb files (plus the two named copies,
"Gremlin Device Helper.exe" and "Gremlin Input Tester.exe"), runs windeployqt on
gremlin_app.exe and "Gremlin Input Tester.exe" with --qmldir <repo>/qml (the same
arguments tools/package_native.py deploy_qt uses, in windeployqt's own layout: Qt
DLLs and plugin folders beside the exes, QML modules under qml/), adds
platforms/qoffscreen.dll, builds the resources folder from the repo (the lists in
package_native: DATA_DIRS, DATA_FILES, DRIVER_DLLS), then checks the result and
exits non-zero with a message when something is missing. It never writes into a
folder whose gremlin_app.exe is running.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import package_native as pkg  # noqa: E402

DEFAULT_QT_BIN = pkg.DEFAULT_QT_DIR / "bin"
# The program's exe in a batch folder keeps its cargo name (not gremlin_platforms.exe).
APP_EXE = "gremlin_app.exe"
# cargo name -> extra named copy.
NAMED_COPIES = {
    "gremlin_device_helper.exe": "Gremlin Device Helper.exe",
    "gremlin_input_tester.exe": "Gremlin Input Tester.exe",
}
QT_TARGETS = (APP_EXE, "Gremlin Input Tester.exe")
# QML modules the program imports that must be in the deployed qml/ folder.
REQUIRED_QML = (
    "QtQuick",
    "QtQuick/Controls",
    "QtQuick/Layouts",
    "QtQuick/Dialogs",
    "QtQuick/Window",
)
QOFFSCREEN = "platforms/qoffscreen.dll"
TIMEOUT = 600.0


class DeployError(RuntimeError):
    pass


def running_exes(name: str) -> list[Path]:
    """Full paths of running processes called `name` (empty when none, or on error)."""
    command = (
        "Get-CimInstance Win32_Process -Filter \"Name='%s'\" | "
        "ForEach-Object { $_.ExecutablePath }" % name
    )
    try:
        done = subprocess.run(
            ["powershell", "-NoLogo", "-NoProfile", "-Command", command],
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise DeployError(f"cannot list running programs: {error}") from error
    return [Path(line.strip()) for line in done.stdout.splitlines() if line.strip()]


def refuse_if_running(
    out: Path, lister: Callable[[str], list[Path]] = running_exes
) -> None:
    here = os.path.normcase(os.path.abspath(out / APP_EXE))
    for path in lister(APP_EXE):
        if os.path.normcase(os.path.abspath(path)) == here:
            raise DeployError(f"{here} is running; refusing to write into its folder")


def find_windeployqt(env: dict[str, str] | None = None) -> Path:
    env = os.environ if env is None else env
    candidates = []
    if env.get("QMAKE"):
        candidates.append(Path(env["QMAKE"]).parent / "windeployqt.exe")
    candidates.append(DEFAULT_QT_BIN / "windeployqt.exe")
    for path in candidates:
        if path.is_file():
            return path
    raise DeployError(
        "windeployqt.exe not found (looked at: %s)" % ", ".join(map(str, candidates))
    )


def copy_programs(target: Path, out: Path) -> None:
    for built in pkg.BINARIES:
        source = target / built
        if not source.is_file():
            raise DeployError(f"{source} not found (build the release first)")
        shutil.copy2(source, out / built)
        pdb = target / (built.removesuffix(".exe").replace("-", "_") + ".pdb")
        if pdb.is_file():
            shutil.copy2(pdb, out / pdb.name)
    for built, named in NAMED_COPIES.items():
        shutil.copy2(out / built, out / named)
        pdb = out / (built.removesuffix(".exe") + ".pdb")
        if pdb.is_file():
            shutil.copy2(pdb, out / (named.removesuffix(".exe") + ".pdb"))


def windeployqt_command(tool: Path, out: Path, repo: Path, target: Path) -> list[str]:
    # package_native.deploy_qt's arguments, without its --plugindir / --qml-deploy-dir
    # (a batch folder uses windeployqt's own layout: plugins beside the exes, qml/).
    return [
        str(tool),
        "--release",
        "--dir",
        str(out),
        "--qmldir",
        str(repo / "qml"),
        "--no-translations",
        "--no-compiler-runtime",
        "--no-system-d3d-compiler",
        "--no-system-dxc-compiler",
        "--no-opengl-sw",
        "--no-ffmpeg",
        str(target),
    ]


def deploy_qt(
    out: Path, repo: Path, tool: Path, runner: Callable[..., object] = subprocess.run
) -> None:
    for name in QT_TARGETS:
        command = windeployqt_command(tool, out, repo, out / name)
        print("deploy_batch: " + " ".join(command), flush=True)
        done = runner(command, cwd=repo, timeout=TIMEOUT, check=False)
        code = getattr(done, "returncode", 0)
        if code:
            raise DeployError(f"windeployqt failed on {name} (exit {code})")
    plugin = tool.parent.parent / "plugins" / QOFFSCREEN
    if plugin.is_file():
        (out / QOFFSCREEN).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(plugin, out / QOFFSCREEN)


def build_resources(repo: Path, res: Path) -> None:
    res.mkdir(parents=True, exist_ok=True)
    for name in pkg.DATA_DIRS:
        shutil.copytree(repo / name, res / name, dirs_exist_ok=True)
    for name in pkg.DATA_FILES:
        shutil.copy2(repo / name, res / name)
    for rel in pkg.DRIVER_DLLS:
        (res / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(repo / rel, res / rel)


def check(out: Path, res: Path) -> list[str]:
    """What is missing from the two folders (empty when the deploy is complete)."""
    problems = []
    names = list(pkg.BINARIES) + list(NAMED_COPIES.values())
    for name in names:
        if not (out / name).is_file():
            problems.append(f"missing program {out / name}")
    for module in REQUIRED_QML:
        if not (out / "qml" / module / "qmldir").is_file():
            problems.append(
                f"missing QML module {module} (no {out / 'qml' / module / 'qmldir'})"
            )
    if not (out / QOFFSCREEN).is_file():
        problems.append(f"missing {out / QOFFSCREEN}")
    for name in pkg.DATA_DIRS:
        if not (res / name).is_dir():
            problems.append(f"missing resources folder {res / name}")
    for name in pkg.DATA_FILES:
        if not (res / name).is_file():
            problems.append(f"missing resources file {res / name}")
    return problems


def deploy(
    target: Path,
    out: Path,
    res: Path,
    repo: Path,
    tool: Path | None = None,
    runner: Callable[..., object] = subprocess.run,
    lister: Callable[[str], list[Path]] = running_exes,
) -> list[str]:
    refuse_if_running(out, lister)
    tool = tool or find_windeployqt()
    out.mkdir(parents=True, exist_ok=True)
    copy_programs(target, out)
    deploy_qt(out, repo, tool, runner)
    build_resources(repo, res)
    # The shipped plugins' DLLs go beside their plugin.json and ui/ (copied from
    # the repo's plugins/ by build_resources), as package_native places them
    # (15-plugins S2).
    for _package, dll in pkg.PLUGIN_DLLS.values():
        if not (target / dll).is_file():
            raise DeployError(
                f"plugin DLL {target / dll} not found (build the release first)"
            )
    pkg.copy_plugin_dlls(target, res)
    return check(out, res) + pkg.plugin_problems(res)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--res", type=Path, required=True)
    parser.add_argument("--repo", type=Path, required=True)
    args = parser.parse_args(argv)
    try:
        problems = deploy(args.target_dir, args.out, args.res, args.repo)
    except DeployError as error:
        print(f"deploy_batch: FAILED: {error}", file=sys.stderr)
        return 2
    if problems:
        print("deploy_batch: FAILED, the deploy is incomplete:", file=sys.stderr)
        for line in problems:
            print("  " + line, file=sys.stderr)
        return 1
    print(f"deploy_batch: OK ({args.out}, {args.res})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
