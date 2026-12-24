# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/test_copy.py: the one way to start a test copy (spec 13 S136, S137) and its
real-data check. No program is started: the command line, the fingerprint, the data
copy and the refusals are tested on fake folders and a fake process."""

import json
import pathlib
import subprocess
import types
import sys
from pathlib import Path

import pytest

TOOLS = pathlib.Path(__file__).resolve().parents[2] / "tools"
sys.path.insert(0, str(TOOLS))
sys.path.insert(0, str(TOOLS / "gremlin_mcp"))

import test_copy  # noqa: E402  # pyright: ignore[reportMissingImports]


def _data(folder: pathlib.Path) -> pathlib.Path:
    (folder / "profiles").mkdir(parents=True)
    (folder / "profiles" / "a.xml").write_text("<p/>", encoding="utf-8")
    (folder / "configuration.json").write_text("{}", encoding="utf-8")
    return folder


def test_command_has_test_home_first_and_never_sets_userprofile() -> None:
    cmd = test_copy.build_command(
        pathlib.Path("E:/x/home"),
        exe="E:/p/gremlin_app.exe",
        screen="DISPLAY5",
        qt_env={"QSG_RENDER_LOOP": "basic"},
        args=["--qml-census"],
    )
    assert cmd[:3] == [
        "E:/p/gremlin_app.exe",
        "--test-home",
        str(pathlib.Path("E:/x/home")),
    ]
    assert cmd[3:5] == ["--test-screen", "DISPLAY5"]
    assert ["--qt-env", "QSG_RENDER_LOOP=basic"] == cmd[5:7]
    assert cmd[-1] == "--qml-census"
    assert "--test-api" not in cmd
    assert not any("USERPROFILE" in part for part in cmd)


def test_no_screen_means_no_test_screen_flag() -> None:
    assert "--test-screen" not in test_copy.build_command(
        pathlib.Path("E:/x"), exe="e.exe"
    )


def test_fingerprint_sees_a_changed_file_and_a_new_file(tmp_path: Path) -> None:
    data = _data(tmp_path / "Gremlin Platforms")
    before = test_copy.real_data_fingerprint(data)
    assert before == test_copy.real_data_fingerprint(data)
    (data / "profiles" / "a.xml").write_text("<p>changed</p>", encoding="utf-8")
    changed = test_copy.real_data_fingerprint(data)
    assert changed != before
    (data / "profiles" / "b.xml").write_text("<p/>", encoding="utf-8")
    assert test_copy.real_data_fingerprint(data) != changed


def test_fingerprint_leaves_out_what_the_users_program_writes(tmp_path: Path) -> None:
    data = _data(tmp_path / "d")
    before = test_copy.real_data_fingerprint(data)
    (data / "logs").mkdir()
    (data / "logs" / "system.log").write_text("line", encoding="utf-8")
    (data / "api").mkdir()
    (data / "api" / "endpoint.json").write_text("{}", encoding="utf-8")
    assert test_copy.real_data_fingerprint(data) == before
    assert "logs" in test_copy.report(data)


def test_missing_folder_has_its_own_value(tmp_path: Path) -> None:
    assert test_copy.real_data_fingerprint(tmp_path / "none") == "missing"


def test_guard_raises_on_a_change(tmp_path: Path) -> None:
    data = _data(tmp_path / "d")
    with pytest.raises(test_copy.RealDataChanged):
        with test_copy.RealDataGuard(data):
            (data / "configuration.json").write_text('{"x": 1}', encoding="utf-8")


def test_guard_passes_when_nothing_changed(tmp_path: Path) -> None:
    data = _data(tmp_path / "d")
    with test_copy.RealDataGuard(data):
        pass


def test_home_must_be_absolute_and_not_on_c(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("USERPROFILE", "C:/Users/Someone")
    with pytest.raises(test_copy.Refused):
        test_copy.check_home(pathlib.Path("relative/home"))
    with pytest.raises(test_copy.Refused):
        test_copy.check_home(pathlib.Path("C:/Users/Someone"))
    with pytest.raises(test_copy.Refused):
        test_copy.check_home(pathlib.Path("C:/temp/home"))
    assert (
        test_copy.check_home(pathlib.Path("E:/RustBuild/mem/_unit")).drive.upper()
        == "E:"
    )


def test_start_refuses_a_folder_that_is_not_a_test_home(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("USERPROFILE", "C:/Users/Someone")
    monkeypatch.setattr(test_copy, "check_home", lambda h: h)  # tmp_path may be on C:
    (tmp_path / "keep.txt").write_text("mine", encoding="utf-8")
    with pytest.raises(test_copy.Refused):
        test_copy.start(tmp_path, exe="never-run.exe")
    assert (tmp_path / "keep.txt").is_file()


def test_copy_user_data_skips_repoints_and_switches_off(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    profile = tmp_path / "profile"
    real = _data(profile / "Gremlin Platforms")
    (real / "logs").mkdir()
    (real / "logs" / "a.log").write_text("x", encoding="utf-8")
    (real / "voices").mkdir()
    (real / "old.bak").write_text("x", encoding="utf-8")
    cfg = {
        "global": {
            "general": {"start-with-windows": {"value": "True"}},
            "internal": {
                "last": {
                    "value": str(real).replace("\\", "\\\\") + "\\\\profiles\\\\a.xml"
                }
            },
        }
    }
    (real / "configuration.json").write_text(json.dumps(cfg), encoding="utf-8")
    monkeypatch.setenv("USERPROFILE", str(profile))
    home = tmp_path / "home"
    test_copy.copy_user_data(home, real)
    out = home / "Gremlin Platforms"
    assert (out / "profiles" / "a.xml").is_file()
    assert (
        not (out / "logs").exists()
        and not (out / "voices").exists()
        and not (out / "old.bak").exists()
    )
    text = (out / "configuration.json").read_text(encoding="utf-8")
    assert str(real).replace("\\", "\\\\") not in text
    saved = json.loads(text)
    assert saved["global"]["general"]["start-with-windows"]["value"] == "False"
    assert saved["global"]["general"]["hidhide-on-start"]["value"] == "False"
    assert test_copy.real_data_fingerprint(real) is not None


def test_check_paths_flags_paths_outside_the_allowed_folders(tmp_path: Path) -> None:
    home = tmp_path / "home"
    answer = {
        "data": str(home / "d"),
        "nested": [str(pathlib.Path("E:/elsewhere/x"))],
        "text": "not a path",
    }
    assert test_copy.check_paths(answer, [home]) == [
        str(pathlib.Path("E:/elsewhere/x"))
    ]


class _Proc:
    pid = 4242
    returncode = 0

    def poll(self) -> int | None:
        return 0

    def wait(self, timeout: float | None = None) -> int:
        return 0

    def kill(self) -> None:
        raise AssertionError("must not kill an ended process")


class _Log:
    closed = False

    def close(self) -> None:
        self.closed = True


def test_stop_checks_the_real_data_folder(tmp_path: Path) -> None:
    data = _data(tmp_path / "d")
    guard = test_copy.RealDataGuard(data).__enter__()
    log = _Log()
    copy = test_copy.TestCopy(tmp_path, _Proc(), log, guard)  # type: ignore[arg-type]
    (data / "configuration.json").write_text('{"changed": true}', encoding="utf-8")
    with pytest.raises(test_copy.RealDataChanged):
        copy.stop()
    assert log.closed


def test_stop_kills_only_its_own_process_after_the_time_limit(tmp_path: Path) -> None:
    data = _data(tmp_path / "d")
    guard = test_copy.RealDataGuard(data).__enter__()
    killed = []

    class Slow(_Proc):
        def poll(self) -> int | None:
            return None

        def wait(self, timeout: float | None = None) -> int:
            if not killed:
                raise subprocess.TimeoutExpired("x", timeout)
            return 0

        def kill(self) -> None:
            killed.append(True)

    test_copy.TestCopy(tmp_path, Slow(), _Log(), guard).stop(timeout_s=0.01)  # type: ignore[arg-type]
    assert killed == [True]


def test_start_points_the_copy_at_the_res_folder_beside_the_program(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Deploy layout <deploy>/app/gremlin_app.exe + <deploy>/res: the copy gets
    GREMLIN_RESOURCE_DIR (without it: 'qml/Main.qml was not found')."""
    (tmp_path / "res" / "qml").mkdir(parents=True)
    (tmp_path / "res" / "qml" / "Main.qml").write_text("", encoding="utf-8")
    (tmp_path / "app").mkdir()
    exe = tmp_path / "app" / "gremlin_app.exe"
    assert test_copy.resource_dir_for(exe) == tmp_path / "res"
    other = tmp_path / "other" / "x" / "gremlin_app.exe"
    assert test_copy.resource_dir_for(other) is None
    monkeypatch.setattr(test_copy, "check_home", lambda h: h)  # tmp_path may be on C:
    monkeypatch.setenv("USERPROFILE", str(tmp_path / "profile"))
    monkeypatch.delenv("GREMLIN_RESOURCE_DIR", raising=False)
    seen = {}

    def fake_popen(command: object, **kw: object) -> None:
        seen["env"] = kw["env"]
        raise RuntimeError("stop here")

    monkeypatch.setattr(test_copy.subprocess, "Popen", fake_popen)
    with pytest.raises(RuntimeError, match="stop here"):
        test_copy.start(tmp_path / "home", exe=exe)
    assert seen["env"]["GREMLIN_RESOURCE_DIR"] == str(tmp_path / "res")


def test_copy_gets_fonts_and_a_1920x1200_off_screen_screen(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """No text was drawn without QT_QPA_FONTDIR and the screen was 800x800: a plain start
    now passes the fonts folder in the environment and a 1920x1200 screen file."""
    fonts = tmp_path / "Windows" / "Fonts"
    fonts.mkdir(parents=True)
    monkeypatch.setenv("WINDIR", str(tmp_path / "Windows"))
    monkeypatch.delenv("QT_QPA_FONTDIR", raising=False)
    home = tmp_path / "home"
    home.mkdir()
    env: dict[str, str] = {}
    args = test_copy.screen_setup(home, env, ["--x"], None)
    assert env["QT_QPA_FONTDIR"] == str(fonts)
    assert args[:3] == ["--x", "-platform", args[2]]
    assert args[2].startswith("offscreen:configfile=")
    screen = json.loads((home / test_copy.SCREEN_FILE).read_text(encoding="utf-8"))
    assert (screen["screens"][0]["width"], screen["screens"][0]["height"]) == (
        1920,
        1200,
    )
    # the drive colon would break Qt's option parser
    assert ":" not in test_copy.screen_config_arg(Path("E:/a/b.json")).split("=", 1)[1]


def test_screen_setup_leaves_a_named_screen_and_own_platform_alone(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("QT_QPA_FONTDIR", raising=False)
    env: dict[str, str] = {}
    assert test_copy.screen_setup(tmp_path, env, ["a"], r"\\.\DISPLAY2") == ["a"]
    assert "QT_QPA_FONTDIR" not in env
    own = ["-platform", "offscreen"]
    assert test_copy.screen_setup(tmp_path, {}, own, None) == own
    assert not (tmp_path / test_copy.SCREEN_FILE).exists()


def test_send_axis_steps_the_fake_clock_past_the_axis_rate_window(
    tmp_path: pathlib.Path,
) -> None:
    """C2-2: an axis move right after Run start lit nothing because its record waits for
    the axis-rate window to end on the fake clock; send_axis steps the clock past it."""
    calls: list[tuple[str, dict]] = []

    class Fake:
        def call(self, name: str, **args: object) -> dict:
            calls.append((name, args))
            return {"axis_rate": 4.0} if name == "trace.controls" else {"handled": True}

    guard = test_copy.RealDataGuard(tmp_path)
    copy = test_copy.TestCopy(tmp_path, types.SimpleNamespace(pid=1), _Log(), guard)  # type: ignore[arg-type]
    copy.client = Fake()  # type: ignore[assignment]
    assert copy.send_axis("Test Stick", 1, 0.42) == {"handled": True}
    assert [c[0] for c in calls] == ["test.send_input", "trace.controls", "test.step_clock"]
    assert calls[-1][1] == {"ms": 260}  # 1 / 4 per second + 10 ms
