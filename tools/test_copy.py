# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The one way to start a Gremlin-Platforms test copy (spec 13 S136, S137).

The copy gets `--test-home <folder>`: the program itself writes the test-home
marker, points its user profile at the folder, turns test mode, offline mode and
the off-screen platform on (on-screen only with `--test-screen <name>`). This
tool never sets USERPROFILE. Standard library only.

It also proves the user's real data folder was not touched: the folder is
fingerprinted (relative path, size, modified time of every file) before the
start and after the stop, and `RealDataChanged` is raised on any difference.
What the user's own running program writes is left out of the fingerprint:
`EXCLUDED` lists it, and `report()` says so.

Off-screen defaults (`start`, one place: `screen_setup`): a deploy folder has no
app/lib/fonts, so Qt's off-screen platform draws NO text unless QT_QPA_FONTDIR names
the Windows fonts, and its screen is only 800x800. A copy started without
`--test-screen` therefore gets QT_QPA_FONTDIR=<Windows>/Fonts in its process
environment (kept if already set) and `-platform offscreen:configfile=<json>` for a
1920x1200 screen (`SCREEN_W` x `SCREEN_H`; an `args` list that has its own
`-platform` is left alone). `--qt-env QT_QPA_FONTDIR=...` is NOT the way: that flag
only takes the checked list of 13 S135, which does not hold this variable, so the
program refuses it. (Change the list only through the spec.)
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools" / "gremlin_mcp"))
import mcp_ctl_client as ctl  # noqa: E402  (tools/gremlin_mcp/)

DEPLOY = Path("E:/RustBuild/act-stage2-deploy")
DATA = "Gremlin Platforms"
MARKER = "gremlin-test-home.marker"
EXE_ENV = "GREMLIN_TEST_COPY_EXE"

# What the user's own running program writes while a test copy runs; these top-level
# names (lower case) are not part of the real-data fingerprint.
EXCLUDED = ("logs", "api", "gremlin.lock")
# Copied with --copy-from: top-level names that are never copied (and any ".bak").
SKIP_TOP = {
    "api",
    "gremlin.lock",
    "voices",
    "_old",
    "backup",
    "logs",
    "updates",
    "export",
}
SCREEN_W, SCREEN_H = 1920, 1200
SCREEN_FILE = "offscreen-screen.json"
TEXT_SUFFIXES = {".json", ".jsonl", ".xml", ".txt", ".ini", ".cfg", ".toml"}


class RealDataChanged(RuntimeError):
    """The real data folder is different after the test copy ran."""


class Refused(RuntimeError):
    """A start that would put the test copy somewhere unsafe."""


def real_data_folder() -> Path:
    return Path(os.environ.get("USERPROFILE", "")) / DATA


def real_data_fingerprint(folder: Path | str) -> str:
    """A hash over relative path, size and modified time of every file under `folder`,
    leaving out `EXCLUDED` at its top level. A missing folder has its own fixed
    value."""
    root = Path(folder)
    if not root.is_dir():
        return "missing"
    digest = hashlib.sha256()
    entries: list[str] = []
    for dirpath, dirnames, filenames in os.walk(root):
        here = Path(dirpath)
        if here == root:
            dirnames[:] = [d for d in dirnames if d.lower() not in EXCLUDED]
            filenames = [f for f in filenames if f.lower() not in EXCLUDED]
        for name in filenames:
            path = here / name
            try:
                st = path.stat()
            except OSError:
                continue
            rel = path.relative_to(root).as_posix().lower()
            entries.append(f"{rel}|{st.st_size}|{st.st_mtime_ns}")
    for line in sorted(entries):
        digest.update(line.encode("utf-8", "surrogateescape") + b"\n")
    return digest.hexdigest()


def report(folder: Path | str | None = None) -> str:
    """One line for a tool's report: which folder was checked and what it leaves out."""
    return (
        f"real data folder {folder or real_data_folder()} fingerprinted; "
        f"left out: {', '.join(EXCLUDED)}"
    )


class RealDataGuard:
    """Context manager: fingerprint before, compare after (raises RealDataChanged)."""

    def __init__(self, folder: Path | str | None = None) -> None:
        self.folder = Path(folder) if folder else real_data_folder()
        self.before = ""

    def __enter__(self) -> RealDataGuard:
        self.before = real_data_fingerprint(self.folder)
        return self

    def check(self) -> None:
        if real_data_fingerprint(self.folder) != self.before:
            raise RealDataChanged(f"{self.folder} changed while the test copy ran")

    def __exit__(self, exc_type: object, *_exc: object) -> None:
        if exc_type is None:
            self.check()


# ---- copying user data
# ------------------------------------------------------------------


def set_cfg(cfg: dict, path: str, value: object, kind: str) -> None:
    """Sets one setting. The file stores every value as text ("1105", "False"); an entry
    already there keeps its own fields, a new one gets the program's usual ones."""
    section, group, key = path.split("/")
    text = ("True" if value else "False") if kind == "bool" else str(value)
    entry = cfg.setdefault(section, {}).setdefault(group, {}).get(key)
    if isinstance(entry, dict) and "value" in entry:
        entry["value"] = text
        return
    props = {"max": 100000, "min": -100000} if kind == "int" else {}
    expose = not path.startswith("global/internal/")
    cfg[section][group][key] = {
        "data_type": kind,
        "expose": expose,
        "properties": props,
        "value": text,
    }


def _path_pattern(folder: Path) -> re.Pattern:
    """The folder written with / or \\ or JSON's \\\\ between parts, any case."""
    parts = [re.escape(p) for p in str(folder).replace("/", "\\").split("\\") if p]
    return re.compile(r"(?:\\\\|\\|/)+".join(parts), re.IGNORECASE)


def repoint(text: str, old: Path, new: Path) -> str:
    """Every mention of the folder `old` becomes `new`, keeping the mention's own
    separator."""

    def swap(m: re.Match) -> str:
        found = m.group(0)
        sep = "\\\\" if "\\\\" in found else ("/" if "/" in found else "\\")
        return sep.join(p for p in str(new).replace("/", "\\").split("\\") if p)

    return _path_pattern(old).sub(swap, text)


def names_path(text: str, folder: Path) -> bool:
    return _path_pattern(folder).search(text) is not None


def check_paths(answer: object, allowed: list[Path]) -> list[str]:
    """Absolute paths in a program.paths answer that are not under an allowed folder."""
    found: list[str] = []

    def walk(v: object) -> None:
        if isinstance(v, dict):
            for x in v.values():
                walk(x)
        elif isinstance(v, list):
            for x in v:
                walk(x)
        elif isinstance(v, str) and re.match(r"^[A-Za-z]:[\\/]", v):
            p = Path(v).resolve()
            if not any(p == a or a in p.parents for a in allowed):
                found.append(v)

    walk(answer)
    return found


def copy_user_data(
    home: Path, data_from: Path, source_profile: Path | None = None
) -> None:
    """Copies a data folder into `home\\Gremlin Platforms` safely: skips `SKIP_TOP` and
    backups, drops devices.json of Screen Saver Mode, switches Screen Saver Mode, Start
    with Windows and HidHide on start off, clears the saved tool-window places, points
    every text mention of the real data folder at the copy and refuses (RuntimeError)
    if a mention is left."""
    dest_root = home / DATA
    dest_root.mkdir(parents=True, exist_ok=True)
    for item in data_from.iterdir():
        if item.name.lower() in SKIP_TOP or ".bak" in item.name.lower():
            continue
        dest = dest_root / item.name
        shutil.copytree(item, dest) if item.is_dir() else shutil.copy2(item, dest)
    (dest_root / "screen saver mode" / "devices.json").unlink(missing_ok=True)
    try:
        cfg = json.loads((dest_root / "configuration.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        cfg = {}
    for path in (
        "global/screen-saver-mode/enabled",
        "global/screen-saver-mode/power-off-on",
        "global/screen-saver-mode/screen-saver-on",
        "global/general/start-with-windows",
        "global/general/hidhide-on-start",
    ):
        set_cfg(cfg, path, False, "bool")
    set_cfg(cfg, "global/general/minimize-to-tray", True, "bool")
    set_cfg(cfg, "global/internal/tool-windows", "{}", "string")
    (dest_root / "configuration.json").write_text(
        json.dumps(cfg, indent=1), encoding="utf-8"
    )
    real = real_data_folder() if source_profile is None else source_profile / DATA
    files = [
        f
        for f in dest_root.rglob("*")
        if f.is_file() and f.suffix.lower() in TEXT_SUFFIXES
    ]
    for f in files:
        text = f.read_text(encoding="utf-8", errors="surrogateescape")
        fixed = repoint(text, real, dest_root)
        if fixed != text:
            f.write_text(fixed, encoding="utf-8", errors="surrogateescape")
    left = [
        str(f)
        for f in files
        if names_path(f.read_text(encoding="utf-8", errors="surrogateescape"), real)
    ]
    if left:
        raise RuntimeError(
            "copied files still name the real data folder: " + "; ".join(left[:5])
        )


# ---- starting
# ---------------------------------------------------------------------------


def default_exe() -> Path:
    env = os.environ.get(EXE_ENV, "").strip()
    return Path(env) if env else DEPLOY / "app" / "gremlin_app.exe"


def check_home(home: Path) -> Path:
    """The folder must be absolute, not on C:, and not the real user profile."""
    if not home.is_absolute():
        raise Refused(f"test home {home} must be an absolute folder")
    resolved = home.resolve()
    real = Path(os.environ.get("USERPROFILE", "")).resolve()
    if resolved == real or real in resolved.parents or resolved.drive.upper() == "C:":
        raise Refused(
            f"test home {resolved} must not be on C: or inside the real user profile"
        )
    return resolved


def build_command(
    home: Path,
    *,
    exe: Path | str | None = None,
    screen: str | None = None,
    qt_env: dict[str, str] | None = None,
    args: object = (),
) -> list[str]:
    """The program's command line: --test-home first (it implies test mode), then the
    optional --test-screen, one --qt-env per switch, then `args`."""
    cmd = [str(exe or default_exe()), "--test-home", str(home)]
    if screen:
        cmd += ["--test-screen", screen]
    for name, value in (qt_env or {}).items():
        cmd += ["--qt-env", f"{name}={value}"]
    return cmd + list(args)


def resource_dir_for(exe: Path | str) -> Path | None:
    """The `res` folder beside the program's folder (the deploy layout
    `<deploy>/app/gremlin_app.exe` + `<deploy>/res`) when it holds qml/Main.qml."""
    res = Path(exe).parent.parent / "res"
    return res if (res / "qml" / "Main.qml").is_file() else None


def fonts_folder() -> Path:
    return Path(os.environ.get("WINDIR", "C:/Windows")) / "Fonts"


def screen_config_arg(file: Path) -> str:
    """Qt's `-platform` value for an off-screen screen described by `file`. A drive
    letter's colon breaks Qt's option parser, so the file is named as a UNC path
    (`//localhost/E$/dir/file`) when it has a drive."""
    path = str(file.resolve()).replace("\\", "/")
    if len(path) > 1 and path[1] == ":":
        path = f"//localhost/{path[0]}${path[2:]}"
    return f"offscreen:configfile={path}"


def screen_setup(
    home: Path, env: dict[str, str], args: list[str], screen: str | None
) -> list[str]:
    """The off-screen defaults (module docstring): fills `env` with the fonts folder and
    returns `args` with the 1920x1200 screen. Nothing when `screen` names a real screen."""
    if screen:
        return args
    fonts = fonts_folder()
    if "QT_QPA_FONTDIR" not in env and fonts.is_dir():
        env["QT_QPA_FONTDIR"] = str(fonts)
    if any(a.startswith("-platform") for a in args):
        return args
    file = home / SCREEN_FILE
    file.write_text(
        json.dumps(
            {
                "screens": [
                    {
                        "name": "s",
                        "x": 0,
                        "y": 0,
                        "width": SCREEN_W,
                        "height": SCREEN_H,
                        "logicalDpiX": 96,
                        "logicalDpiY": 96,
                        "dpr": 1,
                    }
                ]
            }
        ),
        encoding="utf-8",
    )
    return args + ["-platform", screen_config_arg(file)]


def _clean_env() -> dict[str, str]:
    env = dict(os.environ)
    env.pop(ctl.ENDPOINT_ENV, None)
    for name in [n for n in env if n.startswith("PYTEST_")]:
        del env[name]
    return env


class TestCopy:
    """A running test copy. Stops only the process it started, by its own handle."""

    __test__ = False  # not a pytest class

    def __init__(
        self, home: Path, proc: subprocess.Popen, log: object, guard: RealDataGuard
    ) -> None:
        self.home, self.proc, self._log, self.guard = home, proc, log, guard
        self.pid = proc.pid
        self.client: ctl.Client | None = None
        self.endpoint = home / DATA / "api" / "endpoint.json"

    def connect(self, timeout_s: float) -> None:
        deadline = time.monotonic() + timeout_s
        while time.monotonic() < deadline and not self.endpoint.is_file():
            if self.proc.poll() is not None:
                raise RuntimeError(
                    f"the test copy ended at start (exit {self.proc.returncode}): see "
                    f"{self.home / 'program-output.txt'}"
                )
            time.sleep(0.2)
        time.sleep(0.5)
        self.client = ctl.connect(endpoint=self.endpoint)

    def call(self, name: str, args: dict | None = None) -> dict:
        assert self.client is not None, "not connected"
        return self.client.call(name, **(args or {}))

    def send_axis(self, device: str, axis: int, value: float) -> dict:
        """`test.send_input` of an axis, then the clock stepped past Trace's axis-rate window
        (`axis_step_ms`). The program's clock in a test copy is fake and moves only by
        `test.step_clock`: an axis move inside the window of the axis's last record (Run
        start's refresh made one) is held until the window ends (06 S203, 16 S110), so
        without the step the editor's lights, value labels and status bar stay as they were.
        A real stick has real time pass, which is why it lit at once."""
        answer = self.call(
            "test.send_input",
            {"device": device, "kind": "axis", "id": axis, "value": value},
        )
        self.call("test.step_clock", {"ms": self.axis_step_ms()})
        return answer

    def axis_step_ms(self) -> int:
        """One whole axis-rate window (plus 10 ms) from the copy's Trace axis rate."""
        rate = float(self.call("trace.controls").get("axis_rate") or 10.0)
        return int(1000 / max(rate, 0.1)) + 10

    def stop(self, timeout_s: float = 20) -> None:
        try:
            if self.client is not None:
                try:
                    self.client.call("program.exit", discard=True)
                except ctl.ClientError:
                    pass
                self.client.close()
                self.client = None
            try:
                self.proc.wait(timeout=timeout_s)
            except subprocess.TimeoutExpired:
                self.proc.kill()  # our own child, by its own handle
                self.proc.wait(timeout=10)
        finally:
            self._log.close()
        self.guard.check()

    def __enter__(self) -> TestCopy:
        return self

    def __exit__(self, *_exc: object) -> None:
        self.stop()


def start(
    home: Path | str,
    *,
    exe: Path | str | None = None,
    screen: str | None = None,
    qt_env: dict[str, str] | None = None,
    args: object = (),
    copy_from: Path | str | None = None,
    timeout_s: float = 60,
) -> TestCopy:
    """Starts a test copy with its own `home`. `copy_from` copies a data folder in first
    (see `copy_user_data`). The real data folder is fingerprinted before the start."""
    home = check_home(Path(home))
    guard = RealDataGuard().__enter__()
    if home.exists() and any(home.iterdir()) and not (home / MARKER).is_file():
        raise Refused(f"{home} is not empty and is not a test home (no {MARKER})")
    if copy_from:
        if home.exists():
            shutil.rmtree(home)  # a test home of ours (it has the marker)
        home.mkdir(parents=True)
        copy_user_data(home, Path(copy_from))
    home.mkdir(parents=True, exist_ok=True)
    env = _clean_env()
    args = screen_setup(home, env, list(args), screen)  # type: ignore[arg-type]
    command = build_command(home, exe=exe, screen=screen, qt_env=qt_env, args=args)
    log = open(home / "program-output.txt", "w", encoding="utf-8", errors="replace")
    res = resource_dir_for(command[0])
    if res is not None and "GREMLIN_RESOURCE_DIR" not in env:
        env["GREMLIN_RESOURCE_DIR"] = str(res)
    proc = subprocess.Popen(
        command,
        cwd=Path(command[0]).parent,
        env=env,
        stdout=log,
        stderr=log,
        creationflags=0x00000200 if os.name == "nt" else 0,
    )
    copy = TestCopy(home, proc, log, guard)
    try:
        copy.connect(timeout_s)
    except BaseException:
        copy.stop(5)
        raise
    return copy
