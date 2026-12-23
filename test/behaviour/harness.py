# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The behaviour suite's harness: the program in test mode in its own
process, driven only through the control API (spec 13 S32-S37).

Nothing here imports the program's code: the program is a command line
(BEHAVIOUR_PROGRAM, default today's Python program) and every check goes
through tools/gremlin_mcp/mcp_ctl_client.py over the pipe, so the same tests can later
run
against another build of the program (the Rust port) unchanged.
"""

from __future__ import annotations

import os
import pathlib
import shlex
import shutil
import sys
import time
import xml.etree.ElementTree as ElementTree
from collections.abc import Mapping
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)

ROOT = pathlib.Path(__file__).resolve().parents[2]
PROFILES = pathlib.Path(__file__).resolve().parent / "profiles"
USER_SEED = pathlib.Path(__file__).resolve().parent / "user"

# The program to test, as a command line. Empty: the Rust program
# (gremlin_app.exe), found by `rust_program()`.
PROGRAM_ENV = "GREMLIN_BEHAVIOUR_PROGRAM"
# The fake stick test mode provides (native/crates/app/src/test_mode; spec 13 S32).
STICK = "Test Stick"
STICK_ID = "7e570001-0001-7e57-7e57-000000000001"

PIPE_IDLE_S = 110.0
START_TIMEOUT_S = 90.0
# The child's hang watch (test/hang_trace) ends a test program that runs
# longer than this: the whole session, not one test.
SESSION_HANG_LIMIT_S = 900


def rust_program() -> pathlib.Path:
    """The Rust program (native/crates/app, `gremlin_app.exe`): in the folder
    CARGO_TARGET_DIR names, else native/target; release before debug."""
    folders = []
    if os.environ.get("CARGO_TARGET_DIR"):
        folders.append(pathlib.Path(os.environ["CARGO_TARGET_DIR"]))
    folders.append(ROOT / "native" / "target")
    for folder in folders:
        for profile in ("release", "debug"):
            exe = folder / profile / "gremlin_app.exe"
            if exe.is_file():
                return exe
    raise ProgramNotBuilt(
        "no Rust program build found (gremlin_app.exe in CARGO_TARGET_DIR or "
        "native/target); build it, or set GREMLIN_BEHAVIOUR_PROGRAM"
    )


# The file that marks a temporary USERPROFILE as a test home: test.snapshot and
# test.restore
# refuse without it (audit M1/Q4; native test_mode/snapshots.rs TEST_HOME_MARKER). The
# parity_ui harness starts its programs through this class, so both harnesses write it.
TEST_HOME_MARKER = "gremlin-test-home.marker"

QT_FALLBACK_PLUGINS = pathlib.Path("C:/Qt/6.11.2/msvc2022_64/plugins")


def find_qt_plugins(
    exe: pathlib.Path,
    environ: Mapping[str, str] | None = None,
    fallback: pathlib.Path = QT_FALLBACK_PLUGINS,
) -> pathlib.Path | None:
    """The Qt plugin folder with the off-screen platform (platforms/qoffscreen.dll),
    searched like native/crates/app/tests/window_audit.rs `find_plugins`:
    QT_PLUGIN_PATH,
    next to the exe, plugins/, qt/plugins/, the Qt install QMAKE names, then the
    fallback install. A start without it shows a modal Windows error box."""
    env = os.environ if environ is None else environ
    options: list[pathlib.Path] = []
    options += [
        pathlib.Path(p) for p in env.get("QT_PLUGIN_PATH", "").split(os.pathsep) if p
    ]
    options += [exe.parent, exe.parent / "plugins", exe.parent / "qt" / "plugins"]
    if env.get("QMAKE"):
        options.append(pathlib.Path(env["QMAKE"]).parent.parent / "plugins")
    options.append(fallback)
    for folder in options:
        if (folder / "platforms" / "qoffscreen.dll").is_file():
            return folder
    return None


def program_command() -> list[str]:
    """The program's command line, without the test flags (Program.start adds them
    through tools/test_copy.py: --test-home implies test mode)."""
    text = os.environ.get(PROGRAM_ENV, "").strip()
    if text:
        # Windows paths keep their backslashes; quotes only group words.
        command = [
            part[1:-1] if len(part) > 1 and part[0] == part[-1] == '"' else part
            for part in shlex.split(text, posix=(os.name != "nt"))
        ]
    else:
        command = [str(rust_program())]
    return command


def program_child_env(
    home: pathlib.Path, plugins: pathlib.Path | None = None
) -> dict[str, str]:
    """Off-screen, a temporary user folder, test mode, no network; the test
    guards of test/hang_trace kept on (test/child_env.py)."""
    sys.path.insert(0, str(ROOT / "test"))
    from child_env import child_env  # pyright: ignore[reportMissingImports]

    env = child_env(
        str(ROOT),
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_TEST_API="1",
        GREMLIN_OFFLINE="1",
        HTTPS_PROXY="http://127.0.0.1:9",
        QT_QPA_FONTDIR=os.environ.get(
            "QT_QPA_FONTDIR",
            os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"),
        ),
        PYTHONIOENCODING="utf-8",
        PYTHONUNBUFFERED="1",
    )
    # The program refuses to open its pipe inside a pytest process
    # (control_api._under_test): this child is not one.
    for name in [n for n in env if n.startswith("PYTEST_")]:
        del env[name]
    if env.get("GREMLIN_TEST_HANG_LIMIT"):
        env["GREMLIN_TEST_HANG_LIMIT"] = str(SESSION_HANG_LIMIT_S)
        # The program serves calls for the whole session: its main thread
        # idling between them is no stall. A hung call is caught by the
        # client's own time limit instead.
        env["GREMLIN_TEST_STALL_AFTER"] = str(SESSION_HANG_LIMIT_S // 3)
    env.pop(ctl.ENDPOINT_ENV, None)
    if plugins is not None:
        env["QT_PLUGIN_PATH"] = str(plugins)
        env["QT_QPA_PLATFORM_PLUGIN_PATH"] = str(plugins / "platforms")
    return env


# What the program logs when it won't start beside another copy.
ANOTHER_COPY = "Another Gremlin-Platforms window is already running"


class AnotherCopyOpen(RuntimeError):
    """The program would not start next to the copy the user has open."""


class ProgramNotBuilt(AnotherCopyOpen):
    """No Rust program build was found to test. Skips the tests like an open
    copy does (the callers catch AnotherCopyOpen)."""


class Program:
    """The program under test, started in test mode."""

    def __init__(self, home: pathlib.Path) -> None:
        self.home = home
        self.endpoint = home / ctl.USER_DATA_FOLDER / "api" / "endpoint.json"
        self.log_path = home / "program-output.txt"
        self.client: ctl.Client | None = None
        self._tree: Any = None
        self._last_call = time.monotonic()
        self._log: Any = None
        self._guard: Any = None

    def start(self, args: list[str] | None = None) -> None:
        command = program_command()  # first: no build, no start
        plugins = None
        if not os.environ.get(PROGRAM_ENV, "").strip():
            # The Rust program: without the off-screen plugin Qt shows a
            # modal error box on the user's screen, so skip instead.
            plugins = find_qt_plugins(pathlib.Path(command[0]))
            if plugins is None:
                raise ProgramNotBuilt(
                    "no Qt off-screen plugin (platforms/qoffscreen.dll) found "
                    "next to gremlin_app.exe, in its plugins/ or qt/plugins/, "
                    "or in the Qt install (QMAKE, C:/Qt/6.11.2); set "
                    "QT_PLUGIN_PATH. Not starting the program."
                )
        sys.path.insert(0, str(ROOT / "test"))
        sys.path.insert(0, str(ROOT / "tools"))
        import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
        import test_copy  # pyright: ignore[reportMissingImports]  (tools/test_copy.py)

        # The one way to start a test copy: --test-home (test mode, offline, off-screen,
        # the marker), and the real data folder is checked before and after.
        self._guard = test_copy.RealDataGuard().__enter__()
        command = test_copy.build_command(
            self.home, exe=command[0], args=[*command[1:], *(args or [])]
        )

        # The user folder starts as test/behaviour/user/ (the Device
        # Library's module files for the Test Stick and vJoy 1).
        shutil.copytree(USER_SEED, self.home, dirs_exist_ok=True)
        (self.home / ctl.USER_DATA_FOLDER).mkdir(parents=True, exist_ok=True)
        (self.home / TEST_HOME_MARKER).write_text("test home\n", encoding="utf-8")
        self._log = open(self.log_path, "w", encoding="utf-8", errors="replace")
        self._tree = proc_tree.popen(
            command,
            cwd=ROOT,
            env=program_child_env(self.home, plugins),
            stdout=self._log,
            stderr=self._log,
        )
        self.client = self._connect()

    def _connect(self) -> ctl.Client:
        deadline = time.monotonic() + START_TIMEOUT_S
        last: Exception | None = None
        while time.monotonic() < deadline:
            if self._tree.process.poll() is not None:
                if ANOTHER_COPY in self.output():
                    raise AnotherCopyOpen(
                        "Gremlin-Platforms is open on this PC, and the program "
                        "in test mode won't start beside it (its second-copy "
                        "check): close it to run the behaviour suite."
                    )
                code = self._tree.process.returncode
                raise RuntimeError(
                    f"The program ended at start (exit {code}).\n{self.output()}"
                )
            if self.endpoint.is_file():
                try:
                    return ctl.connect(endpoint=self.endpoint)
                except ctl.ClientError as e:
                    last = e
            time.sleep(0.25)
        raise RuntimeError(
            f"The program's control API didn't answer within {START_TIMEOUT_S:.0f} s "
            f"({last}).\n{self.output()}"
        )

    def output(self, chars: int = 6000) -> str:
        try:
            if self._log is not None:
                self._log.flush()
            return self.log_path.read_text(encoding="utf-8", errors="replace")[-chars:]
        except OSError:
            return ""

    def call(self, name: str, /, **args: Any) -> Any:  # noqa: ANN401
        assert self.client is not None
        self._last_call = time.monotonic()
        return self.client.call(name, **args)

    def send(self, kind: str, number: int, value: Any) -> None:  # noqa: ANN401
        """One Test Stick input (test.send_input)."""
        answer = self.call(
            "test.send_input", device=STICK, kind=kind, id=number, value=value
        )
        assert answer["handled"] is True, answer

    def stop(self) -> None:
        if self.client is not None:
            # The program drops a connection that is silent for 2 minutes
            # (core control.rs IDLE): a call on it would only wait.
            if time.monotonic() - self._last_call < PIPE_IDLE_S:
                try:
                    self.client.call("run.stop")
                except ctl.ClientError:
                    pass
            self.client.close()
            self.client = None
        if self._tree is not None:
            self._tree.close()
            self._tree = None
        if self._log is not None:
            self._log.close()
            self._log = None
        if self._guard is not None:
            guard, self._guard = self._guard, None
            guard.check()  # RealDataChanged if the real data folder differs


def _edited(
    source: pathlib.Path, folder: pathlib.Path, changes: Mapping[str, Mapping[str, str]]
) -> pathlib.Path:
    """A copy of the profile with properties of library actions changed:
    {action id: {property name: value}} (as the program would save them)."""
    tree = ElementTree.parse(source)
    for action_id, values in changes.items():
        node = tree.getroot().find(f"./library/action[@id='{action_id}']")
        assert node is not None, f"no action {action_id} in {source.name}"
        for name, value in values.items():
            prop = next(
                (p for p in node.iter("property") if p.findtext("name") == name), None
            )
            assert prop is not None, f"no property {name} on {action_id}"
            value_node = prop.find("value")
            assert value_node is not None
            value_node.text = value
    target = folder / source.name
    tree.write(target, encoding="utf-8", xml_declaration=True)
    return target


class Gremlin:
    """One test's view of the program: load a profile and run it, move the
    Test Stick's inputs, read vJoy 1 and the keys sent."""

    def __init__(self, program: Program, folder: pathlib.Path) -> None:
        self.program = program
        self.folder = folder

    # profiles and the Run

    def load(
        self, name: str, changes: Mapping[str, Mapping[str, str]] | None = None
    ) -> None:
        """Opens test/behaviour/profiles/<name> (a copy, optionally with
        changed action properties) and starts the Run."""
        source = PROFILES / name
        if changes:
            path = _edited(source, self.folder, changes)
        else:
            path = self.folder / source.name
            shutil.copyfile(source, path)
        self.program.call("run.stop")
        self.program.call("profile.load", path=str(path))
        self.program.call("test.reset")
        answer = self.program.call("run.start")
        assert answer == {"run": "running"}, answer

    def state(self) -> dict:
        return self.program.call("state")

    def mode(self) -> str:
        return self.state()["mode"]

    # inputs (the Test Stick)

    def _send(self, kind: str, number: int, value: Any) -> None:  # noqa: ANN401
        self.program.send(kind, number, value)

    def axis_in(self, number: int, value: float) -> None:
        self._send("axis", number, value)

    def press(self, number: int) -> None:
        self._send("button", number, True)

    def release(self, number: int) -> None:
        self._send("button", number, False)

    def tap(self, number: int) -> None:
        self.press(number)
        self.release(number)

    def hat_in(self, number: int, xy: tuple[int, int]) -> None:
        self._send("hat", number, list(xy))

    def tap_hat(self, number: int, xy: tuple[int, int]) -> None:
        self.hat_in(number, xy)
        self.hat_in(number, CENTER)

    def step(self, ms: int) -> dict:
        return self.program.call("test.step_clock", ms=ms)

    # outputs (vJoy 1, keys)

    def outputs(self) -> dict:
        return self.program.call("test.read_outputs")

    def _vjoy(self) -> dict:
        return self.outputs()["vjoy"]["1"]

    def axis(self, number: int) -> float:
        return self._vjoy()["axes"].get(str(number), 0.0)

    def button(self, number: int) -> bool:
        return number in self._vjoy()["buttons"]

    def buttons(self) -> list[int]:
        return list(self._vjoy()["buttons"])

    def changes(self) -> list[dict]:
        """vJoy 1's writes since the last reset, in order: dicts with
        kind (axis, button, hat), id and value (spec 13 S34)."""
        return list(self._vjoy()["changes"])

    def presses(self, number: int) -> int:
        """How many times vJoy 1 button `number` was set down (a repeat
        press of a button already down counts)."""
        return sum(
            1
            for c in self.changes()
            if c["kind"] == "button" and c["id"] == number and c["value"]
        )

    def hat(self, number: int) -> tuple[int, int]:
        x, y = self._vjoy()["hats"].get(str(number), [0, 0])
        return (x, y)


# Hat directions as [x, y] (spec 13 S33).
CENTER = (0, 0)
NORTH = (0, 1)
NORTH_EAST = (1, 1)
EAST = (1, 0)
SOUTH_EAST = (1, -1)
SOUTH = (0, -1)
SOUTH_WEST = (-1, -1)
WEST = (-1, 0)
NORTH_WEST = (-1, 1)
